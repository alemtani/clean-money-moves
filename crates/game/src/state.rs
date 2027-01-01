//! The game state machine (DESIGN.md §6.1).
//!
//! The state is only what the player did. The launderer, the start of the laundering and *k* stay in
//! the scenario, so a state can be stored, logged and replayed without holding hidden information.

use scenario::queue::{Decision, Turn};
use scenario::{ClientId, Day, Scenario};
use thiserror::Error;

use crate::{Action, Outcome, Prepared};

/// A game: playing on a day, or ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Game {
    Playing {
        day: Day,
        /// Whether the player has pressed start on `day`.
        started: bool,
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
    #[error("the day hasn't started yet")]
    NotStarted,
    #[error("the day has already started")]
    AlreadyStarted,
    #[error("client {0} isn't the one in front of you")]
    NotInFront(ClientId),
    #[error("only one report can be filed a day")]
    AlreadyReported,
    #[error("the game has ended")]
    GameEnded,
    #[error("guided practice takes the guide's decisions only")]
    OffGuide,
}

impl Game {
    /// A new game: the first day with someone in the queue, which waits for the player to start it.
    pub fn start(prepared: &Prepared) -> Self {
        // Lint puts the launderer in the queue before the cash-out, so there is such a day.
        let days = 1..prepared.scenario().answer.cash_out_day;
        Game::Playing {
            day: prepared.queue().next_day(days, &[]).unwrap_or(1),
            started: false,
            turns: Vec::new(),
        }
    }

    pub(crate) fn turns(&self) -> &[Turn] {
        match self {
            Game::Playing { turns, .. } | Game::Ended { turns, .. } => turns,
        }
    }
}

/// Apply one action to a game. A rejected action changes nothing.
pub fn apply(game: &Game, action: Action, prepared: &Prepared) -> Result<Game, Rejected> {
    let Game::Playing {
        day,
        started,
        turns,
    } = game
    else {
        return Err(Rejected::GameEnded);
    };
    match action {
        Action::StartDay {} if *started => Err(Rejected::AlreadyStarted),
        Action::StartDay {} => Ok(Game::Playing {
            day: *day,
            started: true,
            turns: turns.clone(),
        }),
        Action::Decide { .. } if !started => Err(Rejected::NotStarted),
        Action::Decide { client, decision } => decide(*day, turns, client, decision, prepared),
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

/// Whether the day's one report is used.
pub(crate) fn reported_on(day: Day, turns: &[Turn]) -> bool {
    let mut today = turns.iter().filter(|t| t.day == day);
    today.any(|t| t.decision == Decision::Report)
}

fn decide(
    day: Day,
    earlier: &[Turn],
    client: ClientId,
    decision: Decision,
    prepared: &Prepared,
) -> Result<Game, Rejected> {
    let scenario = prepared.scenario();
    if prepared.queue().front(day, earlier) != Some(&client) {
        return Err(Rejected::NotInFront(client));
    }
    if decision == Decision::Report && reported_on(day, earlier) {
        return Err(Rejected::AlreadyReported);
    }
    if !guided(scenario, day, &client, decision) {
        return Err(Rejected::OffGuide);
    }
    let laundering = scenario.is_laundering(&client, day);
    let mut turns = earlier.to_vec();
    turns.push(Turn {
        day,
        client,
        decision,
    });
    Ok(match ending(scenario, laundering, decision, &turns) {
        Some(outcome) => Game::Ended {
            outcome,
            turns,
            last_day: day,
        },
        None => carry_on(day, turns, prepared),
    })
}

/// Whether the guide asks for `decision` on `client`, or there's no guide to follow.
fn guided(scenario: &Scenario, day: Day, client: &ClientId, decision: Decision) -> bool {
    scenario.guide_steps(day).is_none_or(|steps| {
        let mut theirs = steps.iter().filter(|step| step.client == *client);
        theirs.any(|step| step.decision == Some(decision))
    })
}

/// How the last of `turns` ends the game, if it does: a `decision` on a client who was
/// `laundering` or not (DESIGN.md §6.1).
fn ending(
    scenario: &Scenario,
    laundering: bool,
    decision: Decision,
    turns: &[Turn],
) -> Option<Outcome> {
    match decision {
        Decision::Report if laundering => Some(Outcome::Caught),
        Decision::Report if reports_filed(turns) >= scenario.rules.max_sars => {
            Some(Outcome::OutOfReports)
        }
        Decision::Close if laundering => Some(Outcome::ClosedLaunderer),
        Decision::Report | Decision::Close | Decision::Watch => None,
    }
}

/// The next client today, or else the next day with someone in the queue. With none before the
/// cash-out, the money is gone.
fn carry_on(day: Day, turns: Vec<Turn>, prepared: &Prepared) -> Game {
    let queue = prepared.queue();
    let cash_out_day = prepared.scenario().answer.cash_out_day;
    if queue.front(day, &turns).is_some() {
        return Game::Playing {
            day,
            started: true,
            turns,
        };
    }
    match queue.next_day(day + 1..cash_out_day, &turns) {
        Some(day) => Game::Playing {
            day,
            started: false,
            turns,
        },
        None => Game::Ended {
            outcome: Outcome::MoneyGone,
            turns,
            last_day: last_day(prepared.scenario()),
        },
    }
}
