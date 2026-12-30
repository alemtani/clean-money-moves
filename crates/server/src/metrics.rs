//! `GET /metrics`, in Prometheus's text format, on a port only the host can reach (DESIGN.md §6.11):
//! how many players start and finish, counted from the stored games and accounts, and since the
//! server started, how fast it answers and how long a score takes. Totals only, so nothing here says
//! who a player is or anything about a case's answer.

use std::collections::HashSet;
use std::time::Instant;

use axum::Router;
use axum::extract::{MatchedPath, Request, State};
use axum::http::header::CONTENT_TYPE;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use prometheus::core::Collector;
use prometheus::{
    Histogram, HistogramOpts, HistogramVec, IntCounterVec, IntGaugeVec, Opts, Registry,
    TEXT_FORMAT, TextEncoder,
};

use crate::access::Access;
use crate::app::AppState;
use crate::auth::PlayerId;
use crate::db::{self, PlayedGame, accounts::StoredAccount};
use crate::error::ApiErrorResponse;

const WEEK_MS: i64 = 7 * 24 * 60 * 60 * 1000;

/// Upper bounds in seconds. Ending a day and scoring a game have targets (DESIGN.md §3), 0.5 s and
/// 2 s, so each is a bound of its own.
const REQUEST_SECONDS: [f64; 10] = [0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 10.0];
const SCORE_SECONDS: [f64; 10] = [0.5, 1.0, 2.0, 3.0, 5.0, 10.0, 20.0, 30.0, 60.0, 300.0];

/// What the server measures as it runs. A clone is another handle on the same numbers.
#[derive(Clone)]
pub struct Metrics {
    registry: Registry,
    requests: HistogramVec,
    rounds: IntCounterVec,
    score_wait: Histogram,
}

impl Metrics {
    pub fn new() -> Metrics {
        let registry = Registry::new();
        let requests = HistogramOpts::new(
            "api_request_seconds",
            "Time to answer an API request, by endpoint and status.",
        );
        let rounds = Opts::new(
            "grading_rounds_total",
            "Rounds of grading, by whether every credit came in.",
        );
        let score_wait = HistogramOpts::new(
            "score_wait_seconds",
            "Time from the end of a game to its score, for games Jev graded.",
        );
        let metrics = Metrics {
            requests: register(
                &registry,
                HistogramVec::new(
                    requests.buckets(REQUEST_SECONDS.to_vec()),
                    &["method", "route", "status"],
                ),
            ),
            rounds: register(&registry, IntCounterVec::new(rounds, &["result"])),
            score_wait: register(
                &registry,
                Histogram::with_opts(score_wait.buckets(SCORE_SECONDS.to_vec())),
            ),
            registry,
        };
        // So both results show from the start, at 0.
        for result in ["ready", "failed"] {
            metrics.rounds.with_label_values(&[result]);
        }
        metrics
    }

    /// A round of grading ended with every credit, or failed.
    pub fn round_ended(&self, ready: bool) {
        let result = if ready { "ready" } else { "failed" };
        self.rounds.with_label_values(&[result]).inc();
    }

    /// A game got its score `wait_ms` after it ended.
    pub fn score_stored(&self, wait_ms: i64) {
        self.score_wait.observe(wait_ms as f64 / 1000.0);
    }
}

fn register<M: Collector + Clone + 'static>(registry: &Registry, made: prometheus::Result<M>) -> M {
    let metric = made.expect("the names are valid");
    registry
        .register(Box::new(metric.clone()))
        .expect("each name is registered once");
    metric
}

/// Time an API request. The endpoint is the route's pattern, so no ID gets into the metrics.
pub async fn time_request(
    State(state): State<AppState>,
    route: MatchedPath,
    request: Request,
    next: Next,
) -> Response {
    let method = request.method().clone();
    let start = Instant::now();
    let response = next.run(request).await;
    let status = response.status();
    let labels = [method.as_str(), route.as_str(), status.as_str()];
    state
        .metrics
        .requests
        .with_label_values(&labels)
        .observe(start.elapsed().as_secs_f64());
    response
}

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
    // Counted afresh each time, so they get a registry of their own.
    let players = Registry::new();
    register(&players, gauge(&steps, now));
    let mut families = players.gather();
    families.extend(state.metrics.registry.gather());
    let text = TextEncoder::new()
        .encode_to_string(&families)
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
fn gauge(steps: &[Step], now: i64) -> prometheus::Result<IntGaugeVec> {
    let help = "Players who reached each step, without testers.";
    let gauge = IntGaugeVec::new(Opts::new("game_players", help), &["step", "window"])?;
    for step in steps {
        for (window, after) in [("all", i64::MIN), ("7d", now - WEEK_MS)] {
            gauge
                .with_label_values(&[step.name, window])
                .set(step.players_after(after));
        }
    }
    Ok(gauge)
}
