//! The score of an ended game (PRD §3.6, DESIGN.md §6.1): the bracket, set by when and on which
//! attempt the launderer was caught, and each client's points within it.

use scenario::Scenario;

use crate::Decided;
use crate::Game;
use crate::view::{Bracket, BracketRow, Score};

/// Every bracket the scenario has, highest first.
pub fn brackets(_scenario: &Scenario) -> Vec<BracketRow> {
    vec![]
}

/// The bracket of an ended game; `None` while it's playing.
pub fn bracket(_scenario: &Scenario, game: &Game) -> Option<BracketRow> {
    matches!(game, Game::Ended { .. }).then_some(BracketRow {
        bracket: Bracket::NotCaught,
        floor: 0,
    })
}

/// The score of an ended game, with `credit` giving each graded decision's credit; `None` while
/// it's playing.
pub fn score(
    _scenario: &Scenario,
    game: &Game,
    _credit: impl Fn(&Decided) -> f64,
) -> Option<Score> {
    matches!(game, Game::Ended { .. }).then_some(Score {
        decision_days: 0,
        clients: vec![],
        earned: 0.0,
        max: 0.0,
        total: 0,
    })
}
