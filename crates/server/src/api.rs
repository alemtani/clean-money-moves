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

/// The body of `POST /api/v1/sessions`. Without one, it makes a guest session.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum CreateSessionRequest {
    Google(SignInRequest),
    /// Makes a new test account. Not for the app, so it has no TypeScript type.
    Test {
        /// The server's `TEST_ACCOUNT_TOKEN`.
        test_token: String,
    },
}

/// Signs in with Google.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SignInRequest {
    /// The code Google sent the browser back with.
    pub code: String,
    /// The one-time secret (PKCE) the browser kept when it sent the player to Google.
    pub code_verifier: String,
    /// Where Google sent the browser back to. Google checks it's the address it was given.
    pub redirect_uri: String,
}

/// `200` from `GET` and `PATCH /api/v1/account`. A guest's is `404`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Account {
    pub alias: String,
}

/// The body of `PATCH /api/v1/account`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AccountChange {
    pub alias: String,
}

/// `200` from `GET /api/v1/scenarios`. Never reveals a typology.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CaseList {
    /// The cases this player may play.
    pub cases: Vec<CaseListItem>,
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
    /// This player has a game on the case and may delete it to start again.
    pub can_start_over: bool,
    /// The ended game's score, or where it stands. Left out until the game ends, so no list sent
    /// during play mentions one, and while an ended game's grading hasn't started: opening its
    /// debrief starts it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub score: Option<CaseScore>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CaseScore {
    /// The score, or why there isn't one yet, in words.
    pub text: String,
    /// How long until the app asks for the list again; `null` once the score is in.
    pub check_again_ms: Option<u32>,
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
    /// `403`: a guest starting a ranked case, or starting over a game this player can't.
    Forbidden,
    /// `404`: no such scenario or game, a game that belongs to someone else, or a guest's account.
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
    /// `400`: Google refused the sign-in's code (used, expired, or another browser's).
    SignInRefused,
    /// `503`: Google can't be reached, or sign-in isn't configured.
    SignInUnavailable,
    /// `409`: another account has the alias.
    AliasTaken,
    /// `500`: something went wrong on the server. The message gives no details.
    Internal,
}
