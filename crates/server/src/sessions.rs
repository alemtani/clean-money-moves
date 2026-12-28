//! `POST /api/v1/sessions` and `DELETE /api/v1/sessions/current` (DESIGN.md §6.3): a guest
//! session, signing in with Google or to a test account, and signing out.

use axum::Json;
use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use axum::http::StatusCode;
use openidconnect::RedirectUrl;

use crate::access::test_player;
use crate::accounts::Alias;
use crate::api::{CreateSessionRequest, CreateSessionResponse, SignInRequest};
use crate::app::AppState;
use crate::auth::{Player, PlayerId, encode_token, token_hash};
use crate::db::{self, accounts::SignIn};
use crate::error::ApiErrorResponse;
use crate::google::{Code, GoogleError};

/// With no body, a guest session with its own new player. With a code from Google, a signed-in
/// session, which ends the one that asked. With the test token, a session of a new test account.
pub async fn create_session(
    State(state): State<AppState>,
    from: Option<Player>,
    body: Result<Option<Json<CreateSessionRequest>>, JsonRejection>,
) -> Result<(StatusCode, Json<CreateSessionResponse>), ApiErrorResponse> {
    let body = body.map_err(|e| ApiErrorResponse::bad_request(e.body_text()))?;
    let token = match body {
        None => guest(&state).await?,
        Some(Json(CreateSessionRequest::Google(request))) => sign_in(&state, from, request).await?,
        Some(Json(CreateSessionRequest::Test { test_token })) => {
            test_account(&state, &test_token).await?
        }
    };
    Ok((StatusCode::CREATED, Json(CreateSessionResponse { token })))
}

async fn guest(state: &AppState) -> Result<String, ApiErrorResponse> {
    let token = encode_token(&state.deps.ids.token_bytes());
    let hash = token_hash(&token);
    let id = PlayerId(state.deps.ids.uuid().to_string());
    let now = state.deps.clock.now_ms();
    state
        .db
        .call(move |conn| db::insert_guest(conn, &id, &hash, now))
        .await?;
    Ok(token)
}

async fn sign_in(
    state: &AppState,
    from: Option<Player>,
    request: SignInRequest,
) -> Result<String, ApiErrorResponse> {
    let redirect = RedirectUrl::new(request.redirect_uri)
        .map_err(|_| ApiErrorResponse::bad_request("redirect_uri isn't a URL"))?;
    let google = state
        .google
        .as_ref()
        .ok_or_else(ApiErrorResponse::sign_in_unavailable)?;
    let now = state.deps.clock.now_ms();
    let code = Code {
        code: request.code,
        verifier: request.code_verifier,
        redirect,
    };
    let identity = google
        .identify(code, now)
        .await
        .map_err(|error| match error {
            GoogleError::Refused => ApiErrorResponse::sign_in_refused(),
            GoogleError::Unavailable(why) => {
                eprintln!("sign-in failed: {why}");
                ApiErrorResponse::sign_in_unavailable()
            }
        })?;
    let token = encode_token(&state.deps.ids.token_bytes());
    let sign_in = SignIn {
        identity,
        from: from.map(|player| player.session),
        token_hash: token_hash(&token),
        new_player: PlayerId(state.deps.ids.uuid().to_string()),
        aliases: Alias::made_up(state.deps.ids.uuid()),
        now,
    };
    state
        .db
        .call(move |conn| db::accounts::sign_in(conn, &sign_in))
        .await?;
    Ok(token)
}

/// Each call makes its own account, so testers play side by side. Hashes are compared, so the time it
/// takes says nothing about the token.
async fn test_account(state: &AppState, test_token: &str) -> Result<String, ApiErrorResponse> {
    if state.test_token != Some(token_hash(test_token)) {
        return Err(ApiErrorResponse::sign_in_refused());
    }
    let token = encode_token(&state.deps.ids.token_bytes());
    let hash = token_hash(&token);
    let player = test_player(state.deps.ids.uuid());
    let now = state.deps.clock.now_ms();
    state
        .db
        .call(move |conn| db::accounts::insert_test_account(conn, &player, &hash, now))
        .await?;
    Ok(token)
}

/// Sign out: end this session. The player, and an account's games, stay.
pub async fn delete_session(
    State(state): State<AppState>,
    player: Player,
) -> Result<StatusCode, ApiErrorResponse> {
    state
        .db
        .call(move |conn| db::delete_session(conn, &player.session))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
