//! Acting on a game (DESIGN.md §6.4): `POST /api/v1/games/{id}/actions`. The ownership check
//! and the three steps (a seen key's stored response, `If-Match`, apply and store) run in one
//! SQLite transaction.

use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::header::{CONTENT_TYPE, ETAG};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use game::{Action, Game, GameId, apply, build_view};
use rusqlite::{Connection, TransactionBehavior};
use scenario::MAX_REASON_CHARS;
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::{Player, PlayerId};
use crate::db::{self, NewAction, StoredResponse};
use crate::error::ApiErrorResponse;
use crate::etag::{IfMatch, etag, if_match};
use crate::games::{LoadedGame, owned_or_404};
use crate::grading;
use crate::store::ScenarioStore;

/// One player intent, made by the app and reused on every retry of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct IdempotencyKey(Uuid);

/// `Idempotency-Key`: `None` if missing, `400` unless it's a UUID.
fn idempotency_key(headers: &HeaderMap) -> Result<Option<IdempotencyKey>, ApiErrorResponse> {
    let Some(value) = headers.get("idempotency-key") else {
        return Ok(None);
    };
    value
        .to_str()
        .ok()
        .and_then(|text| Uuid::try_parse(text).ok())
        .map(|uuid| Some(IdempotencyKey(uuid)))
        .ok_or_else(|| ApiErrorResponse::bad_request("Idempotency-Key must be a UUID"))
}

impl IdempotencyKey {
    /// Lowercase and hyphenated, so the same UUID in another case is the same key.
    fn stored(&self) -> String {
        self.0.hyphenated().to_string()
    }
}

/// An action's two required headers.
struct Preconditions {
    if_match: IfMatch,
    key: IdempotencyKey,
}

/// `428` if either header is missing, `400` for a key that isn't a UUID.
fn preconditions(headers: &HeaderMap) -> Result<Preconditions, ApiErrorResponse> {
    let key = idempotency_key(headers)?;
    match (if_match(headers), key) {
        (Some(if_match), Some(key)) => Ok(Preconditions { if_match, key }),
        _ => Err(ApiErrorResponse::precondition_required()),
    }
}

/// `400` for a reason over [`MAX_REASON_CHARS`] (DESIGN.md §4: huge or hostile reason text). It's refused, not cut, so what's stored is
/// what the player wrote; checked at the request, so a lower cap later never breaks a replay.
fn check_reasons(action: &Action) -> Result<(), ApiErrorResponse> {
    let Action::EndDay { decisions } = action else {
        return Ok(());
    };
    if decisions
        .iter()
        .any(|d| d.reason.chars().count() > MAX_REASON_CHARS)
    {
        return Err(ApiErrorResponse::bad_request(format!(
            "a reason is at most {MAX_REASON_CHARS} characters"
        )));
    }
    Ok(())
}

/// Act on a game. The headers and body are checked before the database is touched; the rest
/// runs in one transaction, which a refusal rolls back.
pub async fn post_action(
    State(state): State<AppState>,
    player: Player,
    Path(id): Path<GameId>,
    headers: HeaderMap,
    body: Result<Json<Action>, JsonRejection>,
) -> Result<Response, ApiErrorResponse> {
    let pre = preconditions(&headers)?;
    // axum's own rejection is plain text, and `422` for JSON of the wrong shape; `422` here
    // means the rules refused the action.
    let Json(action) = body.map_err(|e| ApiErrorResponse::bad_request(e.body_text()))?;
    check_reasons(&action)?;
    let store = Arc::clone(&state.scenarios);
    let now = state.deps.clock.now_ms();
    let (stored, ended) = state
        .db
        .try_call(move |conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let (stored, ended) = act(&tx, &store, &player.id, &id, &pre, action, now)?;
            // The game just ended: its grading row goes in with the action that ended it.
            let ended = match ended {
                Some(ended) => {
                    let next = grading::next(&tx, &ended, now)?;
                    Some((ended, next))
                }
                None => None,
            };
            tx.commit()?;
            Ok::<_, ApiErrorResponse>((stored, ended))
        })
        .await?;
    // Grade its reasons in the background, so the score is ready when the debrief opens.
    if let Some((ended, next)) = ended {
        grading::run(&state, ended, next);
    }
    Ok(stored_response(stored))
}

/// The ownership check, then DESIGN.md §6.4's three steps: a seen key gets its stored response,
/// a stale `If-Match` gets `412` with the current view, and anything else is applied and stored.
/// With the response comes the game, if this action ended it.
fn act(
    conn: &Connection,
    store: &ScenarioStore,
    player: &PlayerId,
    id: &GameId,
    pre: &Preconditions,
    action: Action,
    now: i64,
) -> Result<(StoredResponse, Option<LoadedGame>), ApiErrorResponse> {
    let owned = owned_or_404(conn, player, id)?;
    let key = pre.key.stored();
    if let Some(stored) = db::stored_response(conn, &owned, &key)? {
        return Ok((stored, None));
    }
    let loaded = LoadedGame::load(conn, store, owned)?;
    if !pre.if_match.matches(loaded.version) {
        return Err(ApiErrorResponse::version_mismatch(loaded.view()));
    }
    apply_and_store(conn, &loaded, action, &key, now)
}

/// Apply `action`, or `422` if the rules refuse it, and store it with its key and the response.
/// The game comes back too if the action ended it.
fn apply_and_store(
    conn: &Connection,
    loaded: &LoadedGame,
    action: Action,
    key: &str,
    now: i64,
) -> Result<(StoredResponse, Option<LoadedGame>), ApiErrorResponse> {
    let game = apply(&loaded.game, action.clone(), loaded.prepared.scenario())
        .map_err(|rejected| ApiErrorResponse::illegal_action(&rejected))?;
    let version = loaded.version + 1;
    let view = build_view(&loaded.prepared, loaded.owned.id(), version, &game);
    let response = StoredResponse {
        seq: version,
        body: serde_json::to_string(&view).expect("a view serializes"),
    };
    let new = NewAction {
        key,
        action: &serde_json::to_string(&action).expect("an action serializes"),
        response: &response,
        now,
    };
    db::insert_action(conn, &loaded.owned, &new)?;
    let ended = matches!(game, Game::Ended { .. }).then(|| LoadedGame {
        owned: loaded.owned.clone(),
        prepared: Arc::clone(&loaded.prepared),
        version,
        game,
    });
    Ok((response, ended))
}

/// `200` with a stored response's body and `ETag`, the same for the first answer and a retry.
fn stored_response(stored: StoredResponse) -> Response {
    let headers = [
        (ETAG, etag(stored.seq)),
        (CONTENT_TYPE, HeaderValue::from_static("application/json")),
    ];
    (StatusCode::OK, headers, stored.body).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(value: &str) -> Result<Option<IdempotencyKey>, ApiErrorResponse> {
        let mut headers = HeaderMap::new();
        headers.insert("idempotency-key", HeaderValue::from_str(value).unwrap());
        idempotency_key(&headers)
    }

    #[test]
    fn no_key_is_none() {
        assert_eq!(idempotency_key(&HeaderMap::new()), Ok(None));
    }

    #[test]
    fn a_key_is_stored_lowercase_and_hyphenated() {
        let stored = |value| key(value).unwrap().unwrap().stored();
        let expected = "abcdefab-1111-4111-8111-111111111111";
        assert_eq!(stored("ABCDEFAB-1111-4111-8111-111111111111"), expected);
        assert_eq!(stored(expected), expected);
    }

    #[test]
    fn a_key_that_isnt_a_uuid_is_400() {
        for value in ["", "retry-1", "abcdefab-1111-4111-8111-11111111111"] {
            let error = key(value).unwrap_err();
            assert_eq!(error.0, axum::http::StatusCode::BAD_REQUEST, "{value}");
        }
    }
}
