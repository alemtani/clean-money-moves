//! Starting and reading games (DESIGN.md §6.3–6.5): `POST /api/v1/scenarios/{id}/games` and
//! `GET /api/v1/games/{id}`, and the loading and replaying of a stored game that every game
//! endpoint shares.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::header::{ETAG, IF_NONE_MATCH, LOCATION};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use game::view::GameView;
use game::{Action, Game, GameId, Prepared, build_view, replay};
use rusqlite::Connection;
use scenario::ScenarioId;

use crate::access::Access;
use crate::api::StartGameResponse;
use crate::app::AppState;
use crate::auth::{Player, PlayerId};
use crate::db::{self, Inserted, NewGame, OwnedGame, StoredGame};
use crate::error::ApiErrorResponse;
use crate::etag::{etag, none_match};
use crate::store::ScenarioStore;

/// A stored game, replayed on the scenario version it's pinned to.
pub(crate) struct LoadedGame {
    pub owned: OwnedGame,
    pub prepared: Arc<Prepared>,
    /// The number of actions applied so far (the `ETag`).
    pub version: u32,
    pub game: Game,
}

impl LoadedGame {
    /// Replay `stored` on its pinned version. Startup checked that version is loaded, and every
    /// action was legal when stored, so a failure means the database was changed by hand: it's
    /// logged and answered with `500`.
    pub fn replay(store: &ScenarioStore, stored: &StoredGame) -> Result<Self, ApiErrorResponse> {
        let owned = &stored.game;
        let corrupt = |what: String| {
            eprintln!("game {}: {what}", owned.id().0);
            ApiErrorResponse::internal()
        };
        let pinned = owned.scenario_version();
        let loaded = store
            .get(owned.scenario_id(), pinned)
            .ok_or_else(|| corrupt(format!("version {pinned} isn't loaded")))?;
        let actions = stored
            .actions
            .iter()
            .map(|json| serde_json::from_str::<Action>(json))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| corrupt(format!("unreadable action: {e}")))?;
        let game = replay(loaded.prepared.scenario(), &actions)
            .map_err(|rejected| corrupt(format!("doesn't replay: {rejected:?}")))?;
        Ok(LoadedGame {
            owned: owned.clone(),
            prepared: Arc::clone(&loaded.prepared),
            version: stored.version(),
            game,
        })
    }

    /// Read `owned`'s actions and replay them.
    pub fn load(
        conn: &Connection,
        store: &ScenarioStore,
        owned: OwnedGame,
    ) -> Result<Self, ApiErrorResponse> {
        Self::replay(store, &db::with_actions(conn, owned)?)
    }

    pub fn view(&self) -> GameView {
        build_view(&self.prepared, self.owned.id(), self.version, &self.game)
    }
}

/// `player`'s game `id`. Someone else's game is `404`, the same as a missing one
/// (DESIGN.md §6.3). Takes a connection so an action can check inside its transaction.
pub(crate) fn owned_or_404(
    conn: &Connection,
    player: &PlayerId,
    id: &GameId,
) -> Result<OwnedGame, ApiErrorResponse> {
    db::owned_game(conn, player, id)?.ok_or_else(ApiErrorResponse::not_found)
}

/// A view response: `status`, the view as JSON, and its `ETag`.
pub(crate) fn view_response(status: StatusCode, view: &GameView) -> Response {
    (status, [(ETAG, etag(view.version))], Json(view)).into_response()
}

/// Start a game on the scenario's current version. `409` with the existing game's ID if the
/// player already has one on it, `403` for a guest on a ranked case, `404` for an unknown
/// scenario.
pub async fn start_game(
    State(state): State<AppState>,
    player: Player,
    Path(scenario_id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    let scenario_id = ScenarioId::new(scenario_id);
    let loaded = state
        .scenarios
        .current(&scenario_id)
        .ok_or_else(ApiErrorResponse::not_found)?;
    let prepared = Arc::clone(&loaded.prepared);
    let id = GameId::new(state.deps.ids.uuid().to_string());
    let practice = loaded.is_practice();
    let testers = Arc::clone(&state.testers);
    let mut new = NewGame {
        id: id.clone(),
        player: player.id,
        scenario_id,
        version: prepared.scenario().version,
        counts: false,
        now: state.deps.clock.now_ms(),
    };
    let inserted = state
        .db
        .try_call(move |conn| {
            let access = Access::of(conn, &testers, &new.player)?;
            if !access.can_play(practice) {
                return Err(ApiErrorResponse::sign_in_required());
            }
            new.counts = access.counts(practice);
            Ok(db::insert_game(conn, &new)?)
        })
        .await?;
    if let Inserted::Exists(existing) = inserted {
        return Err(ApiErrorResponse::game_exists(existing));
    }
    let view = build_view(&prepared, &id, 0, &Game::start(prepared.scenario()));
    let location = HeaderValue::from_str(&format!("/api/v1/games/{}", id.0))
        .expect("a UUID is a valid header");
    let headers = [(LOCATION, location), (ETAG, etag(view.version))];
    let body = StartGameResponse { game_id: id, view };
    Ok((StatusCode::CREATED, headers, Json(body)).into_response())
}

/// Read a game: its view with its `ETag`, or `304` with no body if `If-None-Match` names the
/// game's version. That check reads only the stored version: the game isn't loaded, replayed
/// or built into a view.
pub async fn get_game(
    State(state): State<AppState>,
    player: Player,
    Path(id): Path<GameId>,
    headers: HeaderMap,
) -> Result<Response, ApiErrorResponse> {
    let store = Arc::clone(&state.scenarios);
    let read = state
        .db
        .try_call(move |conn| read_game(conn, &store, &player.id, &id, &headers))
        .await?;
    Ok(match read {
        Read::NotModified(version) => {
            (StatusCode::NOT_MODIFIED, [(ETAG, etag(version))]).into_response()
        }
        Read::Changed(loaded) => view_response(StatusCode::OK, &loaded.view()),
    })
}

enum Read {
    NotModified(u32),
    Changed(Box<LoadedGame>),
}

/// With `If-None-Match`, first compare the stored version (the last action's sequence number);
/// load and replay the game only if it doesn't match.
fn read_game(
    conn: &Connection,
    store: &ScenarioStore,
    player: &PlayerId,
    id: &GameId,
    headers: &HeaderMap,
) -> Result<Read, ApiErrorResponse> {
    let owned = owned_or_404(conn, player, id)?;
    if headers.contains_key(IF_NONE_MATCH) {
        let version = db::version(conn, &owned)?;
        if none_match(headers, version) {
            return Ok(Read::NotModified(version));
        }
    }
    Ok(Read::Changed(Box::new(LoadedGame::load(
        conn, store, owned,
    )?)))
}

/// Start over: delete the player's game and its actions, so its case can be started again. Someone
/// else's game is `404`, the same as a missing one; `403` if this player can't start this one over.
pub async fn delete_game(
    State(state): State<AppState>,
    player: Player,
    Path(id): Path<GameId>,
) -> Result<StatusCode, ApiErrorResponse> {
    let (store, testers) = (Arc::clone(&state.scenarios), Arc::clone(&state.testers));
    state
        .db
        .try_call(move |conn| {
            let game = owned_or_404(conn, &player.id, &id)?;
            let access = Access::of(conn, &testers, &player.id)?;
            if !access.can_start_over(store.is_practice(game.scenario_id())) {
                return Err(ApiErrorResponse::no_starting_over());
            }
            Ok(db::delete_game(conn, &game)?)
        })
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
