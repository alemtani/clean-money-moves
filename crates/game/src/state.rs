//! The game state machine (DESIGN.md §6.1).
//!
//! The state is only what the player did. The launderer, the start of the laundering and *k* stay in
//! the scenario, so a state can be stored, logged and replayed without holding hidden information.

use std::iter;

use scenario::queue::{Decision, Turn};
use scenario::{Day, Scenario};
use thiserror::Error;

use crate::{Action, DayDecision, Outcome, Prepared};

/// A game: playing on a day, or ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Game {
    Playing {
        /// The day to play.
        day: Day,
        turns: Vec<Turn>,
    },
    Ended {
        outcome: Outcome,
        turns: Vec<Turn>,
        last_day: Day,
    },
}

/// Why an action was refused. Nothing is applied or stored (`422`).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum Rejected {
    #[error("the decisions don't follow the day's queue")]
    OutOfOrder,
    #[error("only one report can be filed a day")]
    AlreadyReported,
    #[error("the game has ended")]
    GameEnded,
    #[error("guided practice takes the guide's decisions only")]
    OffGuide,
}

impl Game {
    /// A new game: the first day with someone in the queue.
    pub fn start(prepared: &Prepared) -> Self {
        // Lint puts the launderer in the queue before the cash-out, so there is such a day.
        let days = 1..prepared.scenario().answer.cash_out_day;
        Game::Playing {
            day: prepared.queue().next_day(days, &[]).unwrap_or(1),
            turns: Vec::new(),
        }
    }
}

/// Apply one action to a game. A rejected action changes nothing.
pub fn apply(game: &Game, action: Action, prepared: &Prepared) -> Result<Game, Rejected> {
    let Game::Playing { day, turns } = game else {
        return Err(Rejected::GameEnded);
    };
    match action {
        Action::EndDay { decisions, .. } => end_day(*day, turns, &decisions, prepared),
        // Everyone in practice takes the same path, to the same end (DESIGN.md §6.10).
        Action::GiveUp {} if prepared.scenario().is_practice() => Err(Rejected::OffGuide),
        Action::GiveUp {} => Ok(Game::Ended {
            outcome: Outcome::GaveUp,
            turns: turns.clone(),
            last_day: *day,
        }),
    }
}

/// Rebuild a game from its stored actions, stopping at the first one that is rejected.
pub fn replay(prepared: &Prepared, actions: &[Action]) -> Result<Game, Rejected> {
    actions
        .iter()
        .try_fold(Game::start(prepared), |game, action| {
            apply(&game, action.clone(), prepared)
        })
}

/// The last day the player can act: the day before the cash-out (*k* − 1).
pub(crate) fn last_day(scenario: &Scenario) -> Day {
    scenario.answer.cash_out_day - 1
}

/// The number of reports filed.
pub(crate) fn reports_filed(turns: &[Turn]) -> u8 {
    let filed = turns.iter().filter(|t| t.decision == Decision::Report);
    u8::try_from(filed.count()).unwrap_or(u8::MAX)
}

/// The day's turns join the `earlier` ones, and the game ends on them or goes on to the next day.
fn end_day(
    day: Day,
    earlier: &[Turn],
    decisions: &[DayDecision],
    prepared: &Prepared,
) -> Result<Game, Rejected> {
    let today = todays_turns(day, earlier, decisions, prepared)?;
    let turns = [earlier, &today].concat();
    Ok(match ending(prepared.scenario(), &today, &turns) {
        Some(outcome) => Game::Ended {
            outcome,
            turns,
            last_day: day,
        },
        None => next_day(day, turns, prepared),
    })
}

/// A turn for everyone in the queue: what the player decided, and keeping watch on anyone they
/// didn't get to.
fn todays_turns(
    day: Day,
    earlier: &[Turn],
    decisions: &[DayDecision],
    prepared: &Prepared,
) -> Result<Vec<Turn>, Rejected> {
    let queue = prepared.queue().queue(day, earlier);
    let decided = decisions.iter().map(|d| &d.client);
    if !decided.eq(queue.iter().copied().take(decisions.len())) {
        return Err(Rejected::OutOfOrder);
    }
    let made = decisions.iter().map(|d| d.decision);
    let turns: Vec<Turn> = queue
        .into_iter()
        .zip(made.chain(iter::repeat(Decision::Watch)))
        .map(|(client, decision)| Turn {
            day,
            client: client.clone(),
            decision,
        })
        .collect();
    if reports_filed(&turns) > 1 {
        return Err(Rejected::AlreadyReported);
    }
    if !turns.iter().all(|turn| guided(prepared.scenario(), turn)) {
        return Err(Rejected::OffGuide);
    }
    Ok(turns)
}

/// Whether the guide asks for `turn`, or there's no guide to follow.
fn guided(scenario: &Scenario, turn: &Turn) -> bool {
    scenario.guide_steps(turn.day).is_none_or(|steps| {
        let mut theirs = steps.iter().filter(|step| step.client == turn.client);
        theirs.any(|step| step.decision == Some(turn.decision))
    })
}

/// How `today`'s turns end the game, if they do; `turns` is every turn of the game (DESIGN.md §6.1).
/// What became of the launderer comes before running out of reports.
fn ending(scenario: &Scenario, today: &[Turn], turns: &[Turn]) -> Option<Outcome> {
    let laundering = today
        .iter()
        .find(|t| scenario.is_laundering(&t.client, t.day));
    match laundering.map(|t| t.decision) {
        Some(Decision::Report) => Some(Outcome::Caught),
        Some(Decision::Close) => Some(Outcome::ClosedLaunderer),
        // Without a catch, every report was wrong.
        Some(Decision::Watch) | None => {
            (reports_filed(turns) >= scenario.rules.max_sars).then_some(Outcome::OutOfReports)
        }
    }
}

/// The next day with someone in the queue. With none before the cash-out, the money is gone.
fn next_day(day: Day, turns: Vec<Turn>, prepared: &Prepared) -> Game {
    let cash_out_day = prepared.scenario().answer.cash_out_day;
    match prepared.queue().next_day(day + 1..cash_out_day, &turns) {
        Some(day) => Game::Playing { day, turns },
        None => Game::Ended {
            outcome: Outcome::MoneyGone,
            turns,
            last_day: last_day(prepared.scenario()),
        },
    }
}
