//! `GET /metrics`, in Prometheus's text format, on a port only the host can reach (DESIGN.md §6.11):
//! how many players start and finish, counted from the stored games and accounts. Totals only, so
//! nothing here says who a player is or anything about a case's answer.

use std::collections::HashSet;

use axum::Router;
use axum::extract::State;
use axum::http::header::CONTENT_TYPE;
use axum::response::IntoResponse;
use axum::routing::get;
use prometheus::{IntGaugeVec, Opts, Registry, TEXT_FORMAT, TextEncoder};

use crate::access::Access;
use crate::app::AppState;
use crate::auth::PlayerId;
use crate::db::{self, PlayedGame, accounts::StoredAccount};
use crate::error::ApiErrorResponse;

const WEEK_MS: i64 = 7 * 24 * 60 * 60 * 1000;

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/metrics", get(get_metrics))
        .with_state(state)
}

async fn get_metrics(State(state): State<AppState>) -> Result<impl IntoResponse, ApiErrorResponse> {
    let now = state.deps.clock.now_ms();
    let (accounts, games) = state
        .db
        .call(|conn| Ok((db::accounts::all(conn)?, db::played_games(conn)?)))
        .await?;
    let steps = steps(&state, &accounts, &games);
    let registry = Registry::new();
    registry
        .register(Box::new(gauge(&steps, now)))
        .expect("the registry is new");
    let text = TextEncoder::new()
        .encode_to_string(&registry.gather())
        .expect("metrics encode as text");
    Ok(([(CONTENT_TYPE, TEXT_FORMAT)], text))
}

/// Who reached a step, and when (Unix ms). A player can be in it more than once, one for each case.
struct Step<'a> {
    name: &'static str,
    reached: Vec<(&'a PlayerId, i64)>,
}

impl Step<'_> {
    /// How many players reached the step after `after`, each once.
    fn players_after(&self, after: i64) -> i64 {
        let players: HashSet<&str> = self
            .reached
            .iter()
            .filter(|(_, at)| *at > after)
            .map(|(player, _)| player.0.as_str())
            .collect();
        i64::try_from(players.len()).expect("players fit in an i64")
    }
}

/// The steps, without testers: whoever is one now, so their games from before leave the counts too.
fn steps<'a>(
    state: &AppState,
    accounts: &'a [StoredAccount],
    games: &'a [PlayedGame],
) -> [Step<'a>; 5] {
    let testers: HashSet<&str> = accounts
        .iter()
        .filter(|a| {
            Access::of_account(&state.testers, &a.player, a.email.as_deref()) == Access::Tester
        })
        .map(|a| a.player.0.as_str())
        .collect();
    let counted = |player: &PlayerId| !testers.contains(player.0.as_str());
    let played = |practice: bool, when: fn(&PlayedGame) -> Option<i64>| {
        games
            .iter()
            .filter(|g| counted(&g.player) && state.scenarios.is_practice(&g.scenario) == practice)
            .filter_map(|g| Some((&g.player, when(g)?)))
            .collect()
    };
    let signed_in = accounts.iter().filter(|a| counted(&a.player));
    let step = |name, reached| Step { name, reached };
    [
        step("practice_started", played(true, |g| g.started_at)),
        step("practice_finished", played(true, |g| g.finished_at)),
        step(
            "signed_in",
            signed_in.map(|a| (&a.player, a.created_at)).collect(),
        ),
        step("ranked_started", played(false, |g| g.started_at)),
        step("ranked_finished", played(false, |g| g.finished_at)),
    ]
}

/// Each step's players, all time and in the 7 days before `now`.
fn gauge(steps: &[Step], now: i64) -> IntGaugeVec {
    let help = "Players who reached each step, without testers.";
    let gauge = IntGaugeVec::new(Opts::new("game_players", help), &["step", "window"])
        .expect("the names are valid");
    for step in steps {
        for (window, after) in [("all", i64::MIN), ("7d", now - WEEK_MS)] {
            gauge
                .with_label_values(&[step.name, window])
                .set(step.players_after(after));
        }
    }
    gauge
}
