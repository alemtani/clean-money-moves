//! Grading the reasons (DESIGN.md §6.7): the action that ends a game starts a round in the
//! background, one Jev request per graded decision, all at once, so the score is usually in by
//! the time the debrief opens. The score is stored once every credit is in and never changes.
//! A sweeper grades failed rounds again, waiting longer after each failure, and takes over a
//! round left pending past its lease (its worker died); opening the debrief only starts a round
//! for a game that has none. Only a game's latest round stores its result.

use std::sync::Arc;
use std::time::Duration;

use futures::future::join_all;
use game::view::{Grading, Score};
use game::{Decided, DecisionKind, credit_of, graded, score};
use rusqlite::Connection;
use scenario::{ClientId, Scenario};
use serde::{Deserialize, Serialize};

use crate::app::AppState;
use crate::config::JevConfig;
use crate::db::{self, Db, OwnedGame, StoredGrading, UnfinishedGrading, WeakDb};
use crate::deps::Deps;
use crate::error::ApiErrorResponse;
use crate::games::LoadedGame;
use crate::metrics::Metrics;
use crate::store::ScenarioStore;

/// The wait after a round's first failure before the sweeper grades it again. It doubles after
/// each further failure, up to [`MAX_RETRY_AFTER_MS`]: quick enough that a blip goes unnoticed,
/// and a long outage costs at most one round per game every five minutes.
pub const RETRY_AFTER_MS: i64 = 10_000;
pub const MAX_RETRY_AFTER_MS: i64 = 300_000;

/// How often the sweeper looks for rounds that are due.
pub const SWEEP_EVERY: Duration = Duration::from_secs(10);

/// Jev, through OpenRouter's Decisions API. Without an API key, every round fails.
pub struct Grader {
    client: Option<jev::Client>,
    model: String,
    /// How long a round may stay pending before the sweeper takes it to have died with its
    /// worker (a restart, say) and starts another: twice the request timeout, since a round's
    /// requests run at once.
    lease_ms: i64,
}

impl Grader {
    pub fn new(config: &JevConfig) -> Self {
        let client = config
            .key
            .as_ref()
            .map(|key| jev::Client::new(&config.url, key.0.clone(), config.timeout));
        let lease = 2 * config.timeout;
        Grader {
            client,
            model: jev::SNAPSHOT.to_owned(),
            lease_ms: i64::try_from(lease.as_millis()).unwrap_or(i64::MAX),
        }
    }
}

/// One graded decision's answer from Jev, its probability that the reason meets the criteria,
/// and the dated snapshot that gave it. The credit is its band ([`credit_of`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Credit {
    client: ClientId,
    probability: f64,
    snapshot: String,
}

/// What the debrief shows of the grading, and whether a round starts now.
pub(crate) enum Next {
    Show(Grading),
    /// Start round number `.0`.
    Start(u32),
}

/// The grading of an ended game as it stands. Starts a round when there's none yet; a game
/// with nothing for Jev to grade gets its score at once.
pub(crate) async fn grading(
    state: &AppState,
    loaded: LoadedGame,
) -> Result<Grading, ApiErrorResponse> {
    let now = state.deps.clock.now_ms();
    let (loaded, next) = state
        .db
        .try_call(move |conn| {
            let tx = conn.transaction()?;
            let next = next(&tx, &loaded, now)?;
            tx.commit()?;
            Ok::<_, ApiErrorResponse>((loaded, next))
        })
        .await?;
    Ok(run(state, loaded, next))
}

/// Decide from the stored row, inside the caller's transaction, so two requests can't both
/// start a round, and an ending action is stored with its grading row or not at all.
pub(crate) fn next(
    conn: &Connection,
    loaded: &LoadedGame,
    now: i64,
) -> Result<Next, ApiErrorResponse> {
    let game = &loaded.owned;
    if let Some(stored) = db::grading(conn, game)? {
        return Ok(Next::Show(from_stored(stored)));
    }
    let scenario = loaded.prepared.scenario();
    let score = if scenario.is_practice() {
        full_credit(scenario, loaded)
    } else if graded(scenario, &loaded.game).is_empty() {
        // No reason to give credit for.
        final_score(scenario, loaded, &[])
    } else {
        return Ok(start(conn, game, now)?);
    };
    db::insert_not_needed(conn, game, &score, now)?;
    Ok(Next::Show(Grading::NotNeeded { score }))
}

/// Start the round `next` asked for, once its row is committed, in the background.
pub(crate) fn run(state: &AppState, loaded: LoadedGame, next: Next) -> Grading {
    match next {
        Next::Show(grading) => grading,
        Next::Start(number) => {
            tokio::spawn(round(Ctx::of(state), loaded, number));
            Grading::Pending
        }
    }
}

pub(crate) fn from_stored(stored: StoredGrading) -> Grading {
    let score = || read_score(stored.score.as_deref().unwrap_or_default());
    match stored.status.as_str() {
        "not_needed" => Grading::NotNeeded { score: score() },
        "ready" => Grading::Ready { score: score() },
        "failed" => Grading::Failed,
        _ => Grading::Pending,
    }
}

fn start(conn: &Connection, game: &OwnedGame, now: i64) -> rusqlite::Result<Next> {
    Ok(Next::Start(db::start_grading(conn, game, now)?))
}

/// A round: every graded decision's request at once, then the credits and the score, or the
/// failure, stored.
async fn round(state: Ctx, loaded: LoadedGame, number: u32) {
    let result = grade_all(&state, &loaded).await;
    state.metrics.round_ended(result.is_ok());
    let now = state.deps.clock.now_ms();
    let owned = loaded.owned.clone();
    let write = match result {
        Ok(credits) => {
            let score = final_score(loaded.prepared.scenario(), &loaded, &credits);
            let credits = serde_json::to_string(&credits).expect("credits serialize");
            let wait = state
                .db
                .call(move |conn| db::grading_ready(conn, &owned, number, &credits, &score, now))
                .await;
            if let Ok(Some(ms)) = wait {
                state.metrics.score_stored(ms);
            }
            wait.map(|_| ())
        }
        Err(error) => {
            eprintln!("game {}: grading failed: {error}", owned.id().0);
            state
                .db
                .call(move |conn| db::grading_failed(conn, &owned, number, &error, now))
                .await
        }
    };
    // Only a broken database refuses these writes, as it would every request.
    write.expect("the grading's outcome is stored");
}

/// Every graded decision's credit, or the first error.
async fn grade_all(state: &Ctx, loaded: &LoadedGame) -> Result<Vec<Credit>, String> {
    let grader = &state.grader;
    let client = grader
        .client
        .as_ref()
        .ok_or("OPENROUTER_API_KEY isn't set")?;
    let scenario = loaded.prepared.scenario();
    let decisions = graded(scenario, &loaded.game);
    let requests: Vec<_> = decisions
        .iter()
        .map(|d| request(scenario, d, &grader.model))
        .collect();
    let answers = join_all(requests.iter().map(|r| jev::grading::grade(client, r))).await;
    decisions
        .iter()
        .zip(answers)
        .map(|(d, answer)| {
            let graded = answer.map_err(|e| e.to_string())?;
            Ok(Credit {
                client: d.client.clone(),
                probability: graded.credit,
                snapshot: graded.snapshot,
            })
        })
        .collect()
}

fn request(
    scenario: &Scenario,
    decided: &Decided,
    model: &str,
) -> jev::Request<jev::grading::State> {
    let reasons = scenario
        .reasons(&decided.client)
        .expect("lint: every client has reason criteria");
    let decision = match decided.kind {
        DecisionKind::Close => jev::grading::Decision::Close,
        DecisionKind::Sar => jev::grading::Decision::Sar,
    };
    jev::grading::request(scenario, reasons, decision, &decided.reason, model)
}

/// The ended game's score with these credits, one for each graded decision.
fn final_score(scenario: &Scenario, loaded: &LoadedGame, credits: &[Credit]) -> Score {
    let credit = |d: &Decided| {
        credits
            .iter()
            .find(|c| c.client == d.client)
            .map(|c| credit_of(c.probability))
            .expect("every graded decision has its credit")
    };
    score(scenario, &loaded.game, credit).expect("the game has ended")
}

/// A guided practice game's score: full credit for every reason. It takes only its guide's
/// reasons, which Jev graded before the case shipped (DESIGN.md §6.10).
fn full_credit(scenario: &Scenario, loaded: &LoadedGame) -> Score {
    score(scenario, &loaded.game, |_| 1.0).expect("the game has ended")
}

/// A stored score; only this server writes them.
fn read_score(json: &str) -> Score {
    serde_json::from_str(json).expect("a stored score reads back")
}

/// The wait before grading a round again that has failed `attempts` times.
fn retry_after(attempts: u32) -> i64 {
    let doublings = attempts.saturating_sub(1).min(5);
    (RETRY_AFTER_MS << doublings).min(MAX_RETRY_AFTER_MS)
}

/// What a round needs from the server.
#[derive(Clone)]
struct Ctx {
    db: Db,
    deps: Deps,
    grader: Arc<Grader>,
    metrics: Metrics,
    scenarios: Arc<ScenarioStore>,
}

impl Ctx {
    fn of(state: &AppState) -> Ctx {
        Ctx {
            db: state.db.clone(),
            deps: state.deps.clone(),
            grader: Arc::clone(&state.grader),
            metrics: state.metrics.clone(),
            scenarios: Arc::clone(&state.scenarios),
        }
    }
}

/// Start the sweeper: every `every`, grade again each failed round whose wait is over and each
/// pending one whose lease ran out. It runs for as long as the server does: a sweep that fails
/// is logged and the next one tries again. It stops only once the server has stopped and closed
/// its database (it holds the database only while it sweeps); the next server process starts a
/// new sweeper, which picks up every unfinished round.
pub(crate) fn spawn_sweeper(state: &AppState, every: Duration) {
    let db: WeakDb = state.db.downgrade();
    let deps = state.deps.clone();
    let grader = Arc::clone(&state.grader);
    let metrics = state.metrics.clone();
    let scenarios = Arc::clone(&state.scenarios);
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(every).await;
            let Some(db) = db.upgrade() else { break };
            let ctx = Ctx {
                db,
                deps: deps.clone(),
                grader: Arc::clone(&grader),
                metrics: metrics.clone(),
                scenarios: Arc::clone(&scenarios),
            };
            sweep(&ctx).await;
        }
    });
}

/// Start a round for every failed one whose wait is over, and every pending one whose lease ran
/// out.
async fn sweep(ctx: &Ctx) {
    let now = ctx.deps.clock.now_ms();
    let lease_ms = ctx.grader.lease_ms;
    let store = Arc::clone(&ctx.scenarios);
    let due = ctx
        .db
        .try_call(move |conn| due_rounds(conn, &store, lease_ms, now))
        .await;
    match due {
        Ok(due) => {
            for (loaded, number) in due {
                tokio::spawn(round(ctx.clone(), loaded, number));
            }
        }
        Err(error) => eprintln!("grading sweep failed: {}", error.1.message),
    }
}

/// The unfinished rounds that are due, each started again (with its new round number) and its
/// game loaded, in one transaction.
fn due_rounds(
    conn: &mut Connection,
    store: &ScenarioStore,
    lease_ms: i64,
    now: i64,
) -> Result<Vec<(LoadedGame, u32)>, ApiErrorResponse> {
    let tx = conn.transaction()?;
    let due: Vec<UnfinishedGrading> = db::unfinished_grading(&tx)?
        .into_iter()
        .filter(|u| {
            let wait = if u.failed {
                retry_after(u.attempts)
            } else {
                lease_ms
            };
            now - u.since >= wait
        })
        .collect();
    let mut started = Vec::new();
    for unfinished in due {
        let number = db::start_grading(&tx, &unfinished.game, now)?;
        started.push((LoadedGame::load(&tx, store, unfinished.game)?, number));
    }
    tx.commit()?;
    Ok(started)
}

/// How long a Jev request may take before it counts as failed (DESIGN.md §6.7).
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(60);
