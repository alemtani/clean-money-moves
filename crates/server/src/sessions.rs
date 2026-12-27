//! `POST /api/v1/sessions`: a new guest session, with its own new player (DESIGN.md §6.3).

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;

use crate::api::CreateSessionResponse;
use crate::app::AppState;
use crate::auth::{PlayerId, encode_token, token_hash};
use crate::db;
use crate::error::ApiErrorResponse;

pub async fn create_session(
    State(state): State<AppState>,
) -> Result<(StatusCode, Json<CreateSessionResponse>), ApiErrorResponse> {
    let token = encode_token(&state.deps.ids.token_bytes());
    let hash = token_hash(&token);
    let id = PlayerId(state.deps.ids.uuid().to_string());
    let now = state.deps.clock.now_ms();
    state
        .db
        .call(move |conn| db::insert_guest(conn, &id, &hash, now))
        .await?;
    Ok((StatusCode::CREATED, Json(CreateSessionResponse { token })))
}
