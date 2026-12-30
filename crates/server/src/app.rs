//! Startup and the router.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::handler::HandlerWithoutStateExt;
use axum::middleware::from_fn_with_state;
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use scenario::ScenarioId;
use thiserror::Error;
use tokio::net::TcpListener;
use tower_http::compression::CompressionLayer;
use tower_http::services::ServeDir;

use crate::access::Testers;
use crate::accounts::{get_account, patch_account};
use crate::actions::post_action;
use crate::auth::{TokenHash, token_hash};
use crate::cases::list_cases;
use crate::config::Config;
use crate::db::{self, Db, DbError};
use crate::debrief::get_debrief;
use crate::deps::Deps;
use crate::error::ApiErrorResponse;
use crate::games::{delete_game, get_game, start_game};
use crate::google::Google;
use crate::grading::{Grader, spawn_sweeper};
use crate::metrics::{self, Metrics, time_request};
use crate::sessions::{create_session, delete_session};
use crate::store::{ScenarioStore, StoreError};

#[derive(Clone)]
pub struct AppState {
    pub db: Db,
    pub scenarios: Arc<ScenarioStore>,
    pub deps: Deps,
    pub grader: Arc<Grader>,
    pub metrics: Metrics,
    /// Sign-in; `None` when it isn't configured.
    pub google: Option<Arc<Google>>,
    pub testers: Arc<Testers>,
    /// The hash of the token that makes test accounts; `None` when it isn't configured.
    pub test_token: Option<TokenHash>,
    pub web_dir: Option<PathBuf>,
}

#[derive(Debug, Error)]
pub enum StartupError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Db(#[from] DbError),
    #[error("scenario {id} version {version} changed since it was first deployed")]
    ChangedVersion { id: ScenarioId, version: u32 },
    #[error("a game is pinned to scenario {id} version {version}, which isn't deployed")]
    MissingVersion { id: ScenarioId, version: u32 },
    #[error("GOOGLE_TOKEN_URL: {0}")]
    BadGoogleUrl(String),
    #[error("WEB_DIR {} has no index.html", .0.display())]
    MissingWebApp(PathBuf),
}

/// What the process serves, each on its own port.
pub struct Servers {
    /// The API and the web app, for players.
    pub app: Router,
    /// `GET /metrics` (`metrics.rs`), for the host only: its port is never public.
    pub metrics: Router,
}

/// Load the scenarios, open and migrate the database, record every scenario version, check
/// that every game's version is deployed, clear the test accounts, start the grading sweeper, and
/// build the routers.
pub fn startup(config: &Config, deps: Deps) -> Result<Servers, StartupError> {
    check_web_dir(config.web_dir.as_deref())?;
    let scenarios = ScenarioStore::load_dir(&config.scenarios_dir)?;
    let db = Db::open(&config.database_path)?;
    record_versions(&db, &scenarios, deps.clock.now_ms())?;
    check_pinned_versions(&db, &scenarios)?;
    // So a changed test token ends what the old one opened, and test games don't pile up.
    db.call_now(|conn| db::accounts::delete_test_accounts(conn))?;
    let google = config.google.as_ref().map(Google::new).transpose();
    let google = google.map_err(StartupError::BadGoogleUrl)?.map(Arc::new);
    let state = AppState {
        db,
        scenarios: Arc::new(scenarios),
        deps,
        grader: Arc::new(Grader::new(&config.jev)),
        metrics: Metrics::new(),
        google,
        testers: Arc::new(config.testers.clone()),
        test_token: config
            .test_account_token
            .as_ref()
            .map(|token| token_hash(&token.0)),
        web_dir: config.web_dir.clone(),
    };
    spawn_sweeper(&state, config.jev.sweep_every);
    Ok(Servers {
        metrics: metrics::router(state.clone()),
        app: router(state),
    })
}

/// A configured web app must have its `index.html`, so a wrong `WEB_DIR` stops startup instead
/// of serving `404`s behind a passing health check.
fn check_web_dir(dir: Option<&Path>) -> Result<(), StartupError> {
    match dir {
        Some(dir) if !dir.join("index.html").is_file() => {
            Err(StartupError::MissingWebApp(dir.to_owned()))
        }
        _ => Ok(()),
    }
}

/// Record each loaded version the first time it's seen. A version already recorded must have
/// the same content hash: a frozen version is never edited in place (DESIGN.md §6.6).
fn record_versions(db: &Db, store: &ScenarioStore, now: i64) -> Result<(), StartupError> {
    db.call_now(|conn| {
        let tx = conn.transaction()?;
        for loaded in store.all() {
            let (id, version) = (loaded.id(), loaded.version());
            match db::recorded_hash(&tx, id, version)? {
                None => db::record_version(&tx, id, version, &loaded.content_hash, now)?,
                Some(hash) if hash == loaded.content_hash => {}
                Some(_) => return Err(StartupError::changed(id, version)),
            }
        }
        Ok(tx.commit()?)
    })
}

/// Every version a game is pinned to must be loaded, so a game never fails mid-play for want
/// of its scenario (DESIGN.md §6.9).
fn check_pinned_versions(db: &Db, store: &ScenarioStore) -> Result<(), StartupError> {
    let pinned = db.call_now(|conn| db::pinned_versions(conn))?;
    match pinned
        .into_iter()
        .find(|(id, v)| store.get(id, *v).is_none())
    {
        Some((id, version)) => Err(StartupError::MissingVersion { id, version }),
        None => Ok(()),
    }
}

impl From<rusqlite::Error> for StartupError {
    fn from(error: rusqlite::Error) -> Self {
        StartupError::Db(error.into())
    }
}

impl StartupError {
    fn changed(id: &ScenarioId, version: u32) -> Self {
        StartupError::ChangedVersion {
            id: id.clone(),
            version,
        }
    }
}

/// The API's routes, under `/api/v1`, with compressed responses (gzip or brotli, as the client
/// asks). A method a path doesn't have is `404`, like an unknown path.
///
/// With a `web_dir`, every other path is a file of the built web app, on the API's origin so
/// it needs no CORS. The app routes by hash (`web/src/route.ts`), so only `/` needs an index.
pub fn router(state: AppState) -> Router {
    let not_found = async || ApiErrorResponse::not_found();
    let mut router = Router::new()
        .route("/api/v1/sessions", post(create_session))
        .route("/api/v1/sessions/current", delete(delete_session))
        .route("/api/v1/account", get(get_account).patch(patch_account))
        .route("/api/v1/scenarios", get(list_cases))
        .route("/api/v1/scenarios/{scenario_id}/games", post(start_game))
        .route("/api/v1/games/{game_id}", get(get_game).delete(delete_game))
        .route("/api/v1/games/{game_id}/actions", post(post_action))
        .route("/api/v1/games/{game_id}/debrief", get(get_debrief))
        .route("/api/v1/health", get(health))
        // Only the routes above: not a file, nor a path that doesn't exist.
        .route_layer(from_fn_with_state(state.clone(), time_request))
        .fallback(not_found)
        .method_not_allowed_fallback(not_found);
    if let Some(dir) = &state.web_dir {
        router = router.fallback_service(
            ServeDir::new(dir)
                .call_fallback_on_method_not_allowed(true)
                .not_found_service(not_found.into_service()),
        );
    }
    router.layer(CompressionLayer::new()).with_state(state)
}

/// The host's health check: the process is up and serving.
async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "status": "ok" }))
}

/// Serve `app` on `listener` until `shutdown` completes, then finish the requests in flight.
pub async fn serve(
    listener: TcpListener,
    app: Router,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> std::io::Result<()> {
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown)
        .await
}
