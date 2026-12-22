//! Grading the reasons (DESIGN.md §6.7): the action that ends a game starts a round in the
//! background, one Jev request per graded decision, all at once, so the score is usually in by
//! the time the debrief opens. The score is stored once every credit is in and never changes.
//! A sweeper grades failed rounds again, waiting longer after each failure; opening the debrief
//! only starts a round for a game that has none.

use std::sync::Arc;
use std::time::Duration;

use futures::future::join_all;
use game::view::{Grading, Score};
use game::{Decided, DecisionKind, graded, score};
use rusqlite::Connection;
use scenario::{ClientId, Scenario};
use serde::{Deserialize, Serialize};

use crate::app::AppState;
use crate::config::JevConfig;
use crate::db::{self, Db, FailedGrading, OwnedGame, StoredGrading, WeakDb};
use crate::deps::Deps;
use crate::error::ApiErrorResponse;
use crate::games::LoadedGame;
use crate::store::ScenarioStore;

/// The wait after a round's first failure before the sweeper grades it again. It doubles after
/// each further failure, up to [`MAX_RETRY_AFTER_MS`], so a long outage costs little.
pub const RETRY_AFTER_MS: i64 = 60_000;
pub const MAX_RETRY_AFTER_MS: i64 = 3_600_000;

/// How often the sweeper looks for failed rounds that are due.
pub const SWEEP_EVERY: Duration = Duration::from_secs(30);

/// Jev, through OpenRouter's Decisions API. Without an API key, every round fails.
pub struct Grader {
    client: Option<jev::Client>,
    model: String,
}

impl Grader {
    pub fn new(config: &JevConfig) -> Self {
        let client = config
            .key
            .as_ref()
            .map(|key| jev::Client::new(&config.url, key.0.clone(), config.timeout));
        Grader {
            client,
            model: jev::SNAPSHOT.to_owned(),
        }
    }
}

/// One graded decision's credit, and the dated snapshot that gave it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Credit {
    client: ClientId,
    credit: f64,
    snapshot: String,
}

/// What the debrief shows of the grading, and whether a round starts now.
enum Next {
    Show(Grading),
    Start,
}

/// The grading of an ended game as it stands. Starts a round when there's none yet; a game
/// with nothing to grade gets its score at once.
pub(crate) async fn grading(
    state: &AppState,
    loaded: LoadedGame,
) -> Result<Grading, ApiErrorResponse> {
    let now = state.deps.clock.now_ms();
    let owned = loaded.owned.clone();
    let scenario = loaded.prepared.scenario();
    let nothing_to_grade = graded(scenario, &loaded.game)
        .is_empty()
        .then(|| final_score(scenario, &loaded, &[]));
    let next = state
        .db
        .try_call(move |conn| next(conn, &owned, nothing_to_grade, now))
        .await?;
    match next {
        Next::Show(grading) => Ok(grading),
        Next::Start => {
            tokio::spawn(round(Ctx::of(state), loaded));
            Ok(Grading::Pending)
        }
    }
}

/// Decide from the stored row, in one call on the connection, so two requests can't both start
/// a round.
fn next(
    conn: &mut Connection,
    game: &OwnedGame,
    nothing_to_grade: Option<Score>,
    now: i64,
) -> Result<Next, ApiErrorResponse> {
    let tx = conn.transaction()?;
    let next = match db::grading(&tx, game)? {
        None => match nothing_to_grade {
            Some(score) => {
                db::insert_not_needed(&tx, game, &score, now)?;
                Next::Show(Grading::NotNeeded { score })
            }
            None => start(&tx, game, now)?,
        },
        Some(stored) => Next::Show(from_stored(stored)),
    };
    tx.commit()?;
    Ok(next)
}

fn from_stored(stored: StoredGrading) -> Grading {
    let score = || read_score(stored.score.as_deref().unwrap_or_default());
    match stored.status.as_str() {
        "not_needed" => Grading::NotNeeded { score: score() },
        "ready" => Grading::Ready { score: score() },
        "failed" => Grading::Failed,
        _ => Grading::Pending,
    }
}

fn start(conn: &Connection, game: &OwnedGame, now: i64) -> rusqlite::Result<Next> {
    db::start_grading(conn, game, now)?;
    Ok(Next::Start)
}

/// A round: every graded decision's request at once, then the credits and the score, or the
/// failure, stored.
async fn round(state: Ctx, loaded: LoadedGame) {
    let result = grade_all(&state, &loaded).await;
    let now = state.deps.clock.now_ms();
    let owned = loaded.owned.clone();
    let write = match result {
        Ok(credits) => {
            let score = final_score(loaded.prepared.scenario(), &loaded, &credits);
            let credits = serde_json::to_string(&credits).expect("credits serialize");
            state
                .db
                .call(move |conn| db::grading_ready(conn, &owned, &credits, &score, now))
                .await
        }
        Err(error) => {
            eprintln!("game {}: grading failed: {error}", owned.id().0);
            state
                .db
                .call(move |conn| db::grading_failed(conn, &owned, &error, now))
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
                credit: graded.credit,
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
            .map(|c| c.credit)
            .expect("every graded decision has its credit")
    };
    score(scenario, &loaded.game, credit).expect("the game has ended")
}

/// A stored score; only this server writes them.
fn read_score(json: &str) -> Score {
    serde_json::from_str(json).expect("a stored score reads back")
}

/// The wait before grading a round again that has failed `attempts` times.
fn retry_after(attempts: u32) -> i64 {
    let doublings = attempts.saturating_sub(1).min(6);
    (RETRY_AFTER_MS << doublings).min(MAX_RETRY_AFTER_MS)
}

/// What a round needs from the server.
#[derive(Clone)]
struct Ctx {
    db: Db,
    deps: Deps,
    grader: Arc<Grader>,
    scenarios: Arc<ScenarioStore>,
}

impl Ctx {
    fn of(state: &AppState) -> Ctx {
        Ctx {
            db: state.db.clone(),
            deps: state.deps.clone(),
            grader: Arc::clone(&state.grader),
            scenarios: Arc::clone(&state.scenarios),
        }
    }
}

/// Start the sweeper: every `every`, grade again each failed round whose wait is over. It
/// stops once the server has, holding the database only while it sweeps.
pub(crate) fn spawn_sweeper(state: &AppState, every: Duration) {
    let db: WeakDb = state.db.downgrade();
    let deps = state.deps.clone();
    let grader = Arc::clone(&state.grader);
    let scenarios = Arc::clone(&state.scenarios);
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(every).await;
            let Some(db) = db.upgrade() else { break };
            let ctx = Ctx {
                db,
                deps: deps.clone(),
                grader: Arc::clone(&grader),
                scenarios: Arc::clone(&scenarios),
            };
            sweep(&ctx).await;
        }
    });
}

/// Start a round for every failed one whose wait is over.
async fn sweep(ctx: &Ctx) {
    let now = ctx.deps.clock.now_ms();
    let store = Arc::clone(&ctx.scenarios);
    let due = ctx
        .db
        .try_call(move |conn| due_rounds(conn, &store, now))
        .await;
    match due {
        Ok(due) => {
            for loaded in due {
                tokio::spawn(round(ctx.clone(), loaded));
            }
        }
        Err(error) => eprintln!("grading sweep failed: {}", error.1.message),
    }
}

/// The failed rounds whose wait is over, each started again and its game loaded, in one
/// transaction.
fn due_rounds(
    conn: &mut Connection,
    store: &ScenarioStore,
    now: i64,
) -> Result<Vec<LoadedGame>, ApiErrorResponse> {
    let tx = conn.transaction()?;
    let due: Vec<FailedGrading> = db::failed_grading(&tx)?
        .into_iter()
        .filter(|f| now - f.failed_at >= retry_after(f.attempts))
        .collect();
    let mut loaded = Vec::new();
    for failed in due {
        db::start_grading(&tx, &failed.game, now)?;
        loaded.push(LoadedGame::load(&tx, store, failed.game)?);
    }
    tx.commit()?;
    Ok(loaded)
}

/// How long a Jev request may take before it counts as failed (DESIGN.md §6.7).
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(60);
