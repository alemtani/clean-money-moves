//! The debrief (DESIGN.md §6.4, §6.7): `GET /api/v1/games/{id}/debrief`.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use game::view::DebriefView;
use game::{GameId, build_debrief};

use crate::app::AppState;
use crate::auth::Player;
use crate::error::ApiErrorResponse;
use crate::games::{LoadedGame, owned_or_404};

/// The debrief of the player's ended game. `409` while it's playing, so nothing hidden is
/// revealed before the end; someone else's game is `404`.
pub async fn get_debrief(
    State(state): State<AppState>,
    player: Player,
    Path(id): Path<GameId>,
) -> Result<Json<DebriefView>, ApiErrorResponse> {
    let store = Arc::clone(&state.scenarios);
    let loaded = state
        .db
        .try_call(move |conn| {
            let owned = owned_or_404(conn, &player.id, &id)?;
            LoadedGame::load(conn, &store, owned)
        })
        .await?;
    build_debrief(&loaded.prepared, loaded.owned.id(), &loaded.game)
        .map(Json)
        .ok_or_else(ApiErrorResponse::game_in_progress)
}
