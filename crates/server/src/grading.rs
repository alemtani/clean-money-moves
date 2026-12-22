//! Grading the reasons (DESIGN.md §6.7), on demand: opening an ended game's debrief starts a
//! round, one Jev request per graded decision in parallel, in the background. The score is
//! stored once every credit is in and never changes. A failed round is shown as such, and the
//! next opening of the debrief, at least [`RETRY_AFTER_MS`] later, runs another.

use std::time::Duration;

use futures::future::join_all;
use game::view::{Grading, Score};
use game::{Decided, DecisionKind, graded, score};
use rusqlite::Connection;
use scenario::{ClientId, Scenario};
use serde::{Deserialize, Serialize};

use crate::app::AppState;
use crate::config::JevConfig;
use crate::db::{self, OwnedGame, StoredGrading};
use crate::error::ApiErrorResponse;
use crate::games::LoadedGame;

/// How long after a failed round the debrief runs another. The app polls about once a second
/// while grading is pending, so without a wait a lasting failure would call Jev every second.
pub const RETRY_AFTER_MS: i64 = 60_000;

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

/// The grading of an ended game as it stands. Starts a round when there's none yet, or the last
/// failed at least [`RETRY_AFTER_MS`] ago; a game with nothing to grade gets its score at once.
pub(crate) async fn grading(
    state: &AppState,
    loaded: LoadedGame,
) -> Result<Grading, ApiErrorResponse> {
    let now = state.deps.clock.now_ms();
    let owned = loaded.owned.clone();
    let scenario = loaded.prepared.scenario();
    let nothing_to_grade = graded(scenario, &loaded.game)
        .is_empty()
        .then(|| score_json(&final_score(scenario, &loaded, &[])));
    let next = state
        .db
        .try_call(move |conn| next(conn, &owned, nothing_to_grade, now))
        .await?;
    match next {
        Next::Show(grading) => Ok(grading),
        Next::Start => {
            tokio::spawn(round(state.clone(), loaded));
            Ok(Grading::Pending)
        }
    }
}

/// Decide from the stored row, in one call on the connection, so two requests can't both start
/// a round.
fn next(
    conn: &mut Connection,
    game: &OwnedGame,
    nothing_to_grade: Option<String>,
    now: i64,
) -> Result<Next, ApiErrorResponse> {
    let tx = conn.transaction()?;
    let next = match db::grading(&tx, game)? {
        None => match nothing_to_grade {
            Some(score) => {
                db::insert_not_needed(&tx, game, &score, now)?;
                Next::Show(Grading::NotNeeded {
                    score: read_score(&score)?,
                })
            }
            None => start(&tx, game, now)?,
        },
        Some(stored) => from_stored(&tx, game, stored, now)?,
    };
    tx.commit()?;
    Ok(next)
}

fn from_stored(
    conn: &Connection,
    game: &OwnedGame,
    stored: StoredGrading,
    now: i64,
) -> Result<Next, ApiErrorResponse> {
    let score = || read_score(stored.score.as_deref().unwrap_or_default());
    Ok(match stored.status.as_str() {
        "not_needed" => Next::Show(Grading::NotNeeded { score: score()? }),
        "ready" => Next::Show(Grading::Ready { score: score()? }),
        "failed" if now - stored.updated_at >= RETRY_AFTER_MS => start(conn, game, now)?,
        "failed" => Next::Show(Grading::Failed),
        _ => Next::Show(Grading::Pending),
    })
}

fn start(conn: &Connection, game: &OwnedGame, now: i64) -> rusqlite::Result<Next> {
    db::start_grading(conn, game, now)?;
    Ok(Next::Start)
}

/// A round: every graded decision's request at once, then the credits and the score, or the
/// failure, stored.
async fn round(state: AppState, loaded: LoadedGame) {
    let result = grade_all(&state, &loaded).await;
    let now = state.deps.clock.now_ms();
    let owned = loaded.owned.clone();
    let write = match result {
        Ok(credits) => {
            let score = score_json(&final_score(loaded.prepared.scenario(), &loaded, &credits));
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
    if let Err(error) = write {
        eprintln!(
            "game {}: storing the grading failed: {error}",
            loaded.owned.id().0
        );
    }
}

/// Every graded decision's credit, or the first error.
async fn grade_all(state: &AppState, loaded: &LoadedGame) -> Result<Vec<Credit>, String> {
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

fn score_json(score: &Score) -> String {
    serde_json::to_string(score).expect("a score serializes")
}

fn read_score(json: &str) -> Result<Score, ApiErrorResponse> {
    serde_json::from_str(json).map_err(|e| {
        eprintln!("a stored score is unreadable: {e}");
        ApiErrorResponse::internal()
    })
}

/// How long a Jev request may take before it counts as failed (DESIGN.md §6.7).
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(60);
