//! Sessions and authorization (DESIGN.md §6.3): new session tokens and the bearer-token extractor.

use axum::extract::{FromRequestParts, OptionalFromRequestParts};
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use axum::http::{HeaderMap, StatusCode};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};

use crate::app::AppState;
use crate::db;
use crate::error::ApiErrorResponse;

/// How long a session lasts without an authorized request: 90 days.
const SESSION_IDLE_MS: i64 = 90 * 24 * 60 * 60 * 1000;

/// A player: a UUID, or a test account's (`access.rs`). Internal: never sent to the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerId(pub String);

/// The player making the request, from `Authorization: Bearer <token>`. A missing, malformed,
/// unknown or expired token is rejected with `401`. Resolving the player also records their
/// session as seen now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Player {
    pub id: PlayerId,
    /// The session the request came in on, by its token's hash.
    pub session: TokenHash,
}

/// SHA-256 of a session's token.
pub type TokenHash = [u8; 32];

/// A token as the app holds it: 256 random bits, base64url without padding (43 characters).
pub fn encode_token(bytes: &[u8; 32]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

/// What the database stores instead of the token.
pub fn token_hash(token: &str) -> TokenHash {
    Sha256::digest(token.as_bytes()).into()
}

/// The token in `Authorization: Bearer <token>`. The scheme is case-insensitive (RFC 9110).
fn bearer_token(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    (scheme.eq_ignore_ascii_case("bearer") && !token.is_empty()).then_some(token)
}

impl FromRequestParts<AppState> for Player {
    type Rejection = ApiErrorResponse;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = bearer_token(&parts.headers).ok_or_else(ApiErrorResponse::unauthorized)?;
        let hash = token_hash(token);
        let now = state.deps.clock.now_ms();
        let id = state
            .db
            .call(move |conn| db::touch_session(conn, &hash, now, now - SESSION_IDLE_MS))
            .await?;
        id.map(|id| Player { id, session: hash })
            .ok_or_else(ApiErrorResponse::unauthorized)
    }
}

/// `Option<Player>`: `None` without a good token, for signing in, which needs no session.
impl OptionalFromRequestParts<AppState> for Player {
    type Rejection = ApiErrorResponse;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Option<Self>, Self::Rejection> {
        match <Player as FromRequestParts<AppState>>::from_request_parts(parts, state).await {
            Ok(player) => Ok(Some(player)),
            Err(e) if e.0 == StatusCode::UNAUTHORIZED => Ok(None),
            Err(e) => Err(e),
        }
    }
}
