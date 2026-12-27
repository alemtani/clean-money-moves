//! The API's requests, responses and errors that aren't game views (DESIGN.md §6.4). Views and
//! actions are in `game`. `ts-rs` generates the web app's types from these.

use game::GameId;
use game::view::GameView;
use scenario::ScenarioId;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// `201` from `POST /api/v1/sessions`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateSessionResponse {
    pub token: String,
}

/// `200` from `GET /api/v1/scenarios`. Never reveals a typology.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CaseList {
    pub cases: Vec<CaseListItem>,
    /// The server runs in dev mode, so the dev reset exists and the app offers "Discard game".
    pub dev_mode: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CaseListItem {
    pub scenario_id: ScenarioId,
    pub title: String,
    pub bank_name: String,
    pub country: String,
    pub status: CaseStatus,
    /// This player's game on the case, if they have one.
    pub game_id: Option<GameId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum CaseStatus {
    NotStarted,
    Playing,
    Ended,
}

/// `201` from `POST /api/v1/scenarios/{scenario_id}/games`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct StartGameResponse {
    pub game_id: GameId,
    pub view: GameView,
}

/// Every error response's body.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ApiError {
    pub code: ErrorCode,
    pub message: String,
    /// With `game_exists` (`409`): the player's existing game on that scenario.
    pub game_id: Option<GameId>,
    /// With `version_mismatch` (`412`): the game as it is now, so the app can redraw.
    pub current_view: Option<GameView>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ErrorCode {
    /// `401`: missing, unknown or expired session token.
    Unauthorized,
    /// `404`: no such scenario or game, or a game that belongs to someone else.
    NotFound,
    /// `400`: a malformed request.
    BadRequest,
    /// `409`: this player already has a game on the scenario.
    GameExists,
    /// `409`: the debrief was asked for while the game is still playing.
    GameInProgress,
    /// `428`: an action without `If-Match` or `Idempotency-Key`.
    PreconditionRequired,
    /// `412`: `If-Match` isn't the game's current version.
    VersionMismatch,
    /// `422`: an action the rules don't allow (a batch the checks refuse, an ended game).
    IllegalAction,
    /// `409`: a feedback retry when feedback hasn't failed.
    FeedbackNotFailed,
    /// `409`: no feedback retries left.
    RetryLimit,
    /// `500`: something went wrong on the server. The message gives no details.
    Internal,
}
