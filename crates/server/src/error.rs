//! Error responses: a status and an [`ApiError`] body. The body is boxed: it can carry a whole
//! game view (`412`), and errors travel through `Result`s on every request.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use game::view::GameView;
use game::{GameId, Rejected};

use crate::api::{ApiError, ErrorCode};
use crate::db::DbError;

#[derive(Debug, Clone, PartialEq)]
pub struct ApiErrorResponse(pub StatusCode, pub Box<ApiError>);

impl ApiErrorResponse {
    pub fn new(status: StatusCode, code: ErrorCode, message: impl Into<String>) -> Self {
        ApiErrorResponse(
            status,
            Box::new(ApiError {
                code,
                message: message.into(),
                game_id: None,
                current_view: None,
            }),
        )
    }

    /// `401`: a missing, malformed, unknown or expired session token.
    pub fn unauthorized() -> Self {
        Self::new(
            StatusCode::UNAUTHORIZED,
            ErrorCode::Unauthorized,
            "a valid session token is required",
        )
    }

    /// `403`: ranked cases need an account.
    pub fn sign_in_required() -> Self {
        Self::new(
            StatusCode::FORBIDDEN,
            ErrorCode::Forbidden,
            "Sign in to play this case.",
        )
    }

    /// `403`: a ranked case is played once.
    pub fn no_starting_over() -> Self {
        Self::new(
            StatusCode::FORBIDDEN,
            ErrorCode::Forbidden,
            "A ranked case can't be started over.",
        )
    }

    pub fn not_found() -> Self {
        Self::new(StatusCode::NOT_FOUND, ErrorCode::NotFound, "not found")
    }

    /// `409`: the player already has `game_id` on this scenario.
    pub fn game_exists(game_id: GameId) -> Self {
        let mut error = Self::new(
            StatusCode::CONFLICT,
            ErrorCode::GameExists,
            "you already have a game on this case",
        );
        error.1.game_id = Some(game_id);
        error
    }

    /// `409`: the debrief was asked for while the game is still playing.
    pub fn game_in_progress() -> Self {
        Self::new(
            StatusCode::CONFLICT,
            ErrorCode::GameInProgress,
            "the debrief opens once the game has ended",
        )
    }

    /// `400`: a malformed request.
    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, ErrorCode::BadRequest, message)
    }

    /// `428`: an action without `If-Match` or `Idempotency-Key`.
    pub fn precondition_required() -> Self {
        Self::new(
            StatusCode::PRECONDITION_REQUIRED,
            ErrorCode::PreconditionRequired,
            "an action needs If-Match and Idempotency-Key headers",
        )
    }

    /// `412`: `If-Match` isn't the game's version. Carries the game as it is now.
    pub fn version_mismatch(current_view: GameView) -> Self {
        let mut error = Self::new(
            StatusCode::PRECONDITION_FAILED,
            ErrorCode::VersionMismatch,
            "this game has moved on",
        );
        error.1.current_view = Some(current_view);
        error
    }

    /// `422`: the rules refuse the action. The message says why.
    pub fn illegal_action(rejected: &Rejected) -> Self {
        Self::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            ErrorCode::IllegalAction,
            rejected.to_string(),
        )
    }

    /// `400`: Google refused the code, so signing in starts again.
    pub fn sign_in_refused() -> Self {
        Self::new(
            StatusCode::BAD_REQUEST,
            ErrorCode::SignInRefused,
            "That sign-in didn't go through, try again.",
        )
    }

    /// `503`: signing in can't work right now. Everything else does.
    pub fn sign_in_unavailable() -> Self {
        Self::new(
            StatusCode::SERVICE_UNAVAILABLE,
            ErrorCode::SignInUnavailable,
            "Signing in isn't available right now, try again later.",
        )
    }

    /// `409`: aliases are unique.
    pub fn alias_taken() -> Self {
        Self::new(
            StatusCode::CONFLICT,
            ErrorCode::AliasTaken,
            "That alias is taken.",
        )
    }

    /// `500`, with no details for the client. The cause goes to the server's log.
    pub fn internal() -> Self {
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            ErrorCode::Internal,
            "internal error",
        )
    }
}

impl IntoResponse for ApiErrorResponse {
    fn into_response(self) -> Response {
        (self.0, Json(*self.1)).into_response()
    }
}

impl From<DbError> for ApiErrorResponse {
    fn from(error: DbError) -> Self {
        eprintln!("database error: {error}");
        ApiErrorResponse::internal()
    }
}

impl From<rusqlite::Error> for ApiErrorResponse {
    fn from(error: rusqlite::Error) -> Self {
        DbError::from(error).into()
    }
}
