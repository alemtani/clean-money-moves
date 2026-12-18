//! The game: actions, outcomes and the player view.
//!
//! The state machine (DESIGN.md §6.1) is in [`state`]; what the bank can see on a day and the
//! facts computed from it are in [`visibility`]; the player view built from both is in
//! [`build`], the debrief of an ended game in [`debrief`], and [`leak`] checks a response for hidden information. This crate is pure: no I/O,
//! no clock, no randomness.

use scenario::ClientId;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

mod alerts;
mod build;
mod debrief;
pub mod leak;
mod state;
pub mod view;
mod visibility;

pub use build::{Prepared, build_view};
pub use debrief::build_debrief;
pub use state::{Game, Rejected, Sar, apply, replay};
pub use visibility::{Visible, released, visible};

/// A game, a random UUID.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(transparent)]
#[ts(export)]
pub struct GameId(pub String);

impl GameId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }
}

/// What a player can do. The JSON is the API's and also how actions are stored, so changes
/// must keep reading stored games (DECISIONS.md "Contract (M0)").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum Action {
    // `{}` rather than unit variants: serde ignores `deny_unknown_fields` on unit variants of an
    // internally tagged enum, so `{ "type": "end_day", "day": 9 }` would be accepted.
    EndDay {},
    FileSar {
        client: ClientId,
        #[serde(default)]
        reason: Option<String>,
    },
    GiveUp {},
}

/// How a game ended (DESIGN.md §2.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Outcome {
    Caught,
    OutOfSars,
    MoneyGone,
    GaveUp,
}

/// The result of a SAR, told to the player the next morning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SarResult {
    Innocent,
    Launderer,
}
