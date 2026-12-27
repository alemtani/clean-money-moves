//! The game: actions, outcomes and the player view.
//!
//! The state machine (DESIGN.md §6.1) is in [`state`]; what the bank can see on a day and the
//! facts computed from it are in [`visibility`]; the player view built from both is in
//! [`build`], the debrief of an ended game in [`debrief`] with its day-by-day [`trail`]
//! and its score from [`score`], and [`leak`] checks a response for hidden information. This crate is pure: no I/O, no clock, no
//! randomness.

use scenario::ClientId;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

mod alerts;
mod build;
mod debrief;
pub mod leak;
mod score;
mod state;
mod trail;
pub mod view;
mod visibility;

pub use build::{Prepared, build_view};
pub use debrief::build_debrief;
pub use score::{bracket, brackets, credit_of, graded, score};
pub use state::{Decided, Game, Rejected, apply, replay};
pub use visibility::{Visible, released, visible, visible_to};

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
    /// The day's decisions as one batch; a client left out stays on EDD (DESIGN.md §6.1). An
    /// empty batch leaves every client on EDD.
    EndDay {
        decisions: Vec<Decision>,
    },
    // `{}` rather than a unit variant: serde ignores `deny_unknown_fields` on unit variants of an
    // internally tagged enum, so `{ "type": "give_up", "day": 9 }` would be accepted.
    GiveUp {},
}

/// One client's decision for the day: a close or a SAR, with the player's reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Decision {
    pub client: ClientId,
    pub decision: DecisionKind,
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum DecisionKind {
    Close,
    Sar,
}

/// How a game ended (DESIGN.md §2.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Outcome {
    Caught,
    ClosedLaunderer,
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
