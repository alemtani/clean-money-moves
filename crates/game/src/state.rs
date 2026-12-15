//! The game state machine (DESIGN.md §6.1).
//!
//! The state is only what the player did. The launderer and *k* stay in the scenario, so a
//! state can be stored, logged and replayed without holding hidden information.

use scenario::{ClientId, Day, Scenario};
use thiserror::Error;

use crate::{Action, Outcome, SarResult};

/// A game: playing on a day, or ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Game {
    Playing {
        day: Day,
        sars: Vec<Sar>,
    },
    Ended {
        outcome: Outcome,
        sars: Vec<Sar>,
        last_day: Day,
    },
}

/// A SAR, filed at the end of `day`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sar {
    pub day: Day,
    pub client: ClientId,
    pub reason: Option<String>,
    pub result: SarResult,
}

/// Why an action was refused. Nothing is applied or stored (`422`).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum Rejected {
    #[error("no SAR can be filed before day {first_sar_day}; it is day {day}")]
    SarTooEarly { day: Day, first_sar_day: Day },
    #[error("client {0} was cleared by an earlier SAR")]
    ClientCleared(ClientId),
    #[error("there is no client {0}")]
    UnknownClient(ClientId),
    #[error("the game has ended")]
    GameEnded,
}

impl Game {
    /// A new game: day 1, no SARs.
    pub fn start() -> Self {
        Game::Playing {
            day: 1,
            sars: Vec::new(),
        }
    }

    /// The number of actions applied so far (the `ETag`). Every action but giving up moves the
    /// day on, and every ending action counts once, so the state carries it.
    pub fn version(&self) -> u32 {
        match self {
            Game::Playing { day, .. } => u32::from(*day) - 1,
            Game::Ended { last_day, .. } => u32::from(*last_day),
        }
    }

    /// The clients a SAR can be filed on today: every client the SAR checks accept, in the
    /// scenario's order. Empty on a day before the first SAR day, and once the game has ended.
    pub fn sar_candidates(&self, scenario: &Scenario) -> Vec<ClientId> {
        let Game::Playing { day, sars } = self else {
            return Vec::new();
        };
        scenario
            .clients
            .iter()
            .map(|client| &client.id)
            .filter(|id| check_sar(*day, sars, id, scenario).is_ok())
            .cloned()
            .collect()
    }

    /// SARs the player can still file: the scenario's `max_sars` minus the SARs filed.
    pub fn sars_left(&self, scenario: &Scenario) -> u8 {
        sars_left(self.shown().1, scenario)
    }

    /// The day a view of this game shows up to (today, or the last day played) and the SARs
    /// filed.
    pub(crate) fn shown(&self) -> (Day, &[Sar]) {
        match self {
            Game::Playing { day, sars } => (*day, sars),
            Game::Ended { last_day, sars, .. } => (*last_day, sars),
        }
    }
}

/// Apply one action to a game. A rejected action changes nothing.
pub fn apply(game: &Game, action: Action, scenario: &Scenario) -> Result<Game, Rejected> {
    let Game::Playing { day, sars } = game else {
        return Err(Rejected::GameEnded);
    };
    let day = *day;
    match action {
        Action::EndDay {} => Ok(end_day(day, sars.clone(), scenario)),
        Action::GiveUp {} => Ok(ended(Outcome::GaveUp, sars.clone(), day)),
        Action::FileSar { client, reason } => file_sar(day, sars, client, reason, scenario),
    }
}

/// Rebuild a game from its stored actions, stopping at the first one that is rejected.
pub fn replay(scenario: &Scenario, actions: &[Action]) -> Result<Game, Rejected> {
    actions.iter().try_fold(Game::start(), |game, action| {
        apply(&game, action.clone(), scenario)
    })
}

/// The last day of play: the day before the cash-out (*k* − 1).
pub(crate) fn last_day(scenario: &Scenario) -> Day {
    scenario.answer.cash_out_day - 1
}

/// The day ends: the next one starts, or after the last day the money is gone.
fn end_day(day: Day, sars: Vec<Sar>, scenario: &Scenario) -> Game {
    if day >= last_day(scenario) {
        ended(Outcome::MoneyGone, sars, day)
    } else {
        Game::Playing { day: day + 1, sars }
    }
}

fn ended(outcome: Outcome, sars: Vec<Sar>, last_day: Day) -> Game {
    Game::Ended {
        outcome,
        sars,
        last_day,
    }
}

/// A SAR takes effect at the end of the day it's filed.
fn file_sar(
    day: Day,
    sars: &[Sar],
    client: ClientId,
    reason: Option<String>,
    scenario: &Scenario,
) -> Result<Game, Rejected> {
    check_sar(day, sars, &client, scenario)?;
    let result = if client == scenario.answer.launderer {
        SarResult::Launderer
    } else {
        SarResult::Innocent
    };
    let mut sars = sars.to_vec();
    sars.push(Sar {
        day,
        client,
        reason,
        result,
    });
    Ok(match result {
        SarResult::Launderer => ended(Outcome::Caught, sars, day),
        SarResult::Innocent if sars_left(&sars, scenario) == 0 => {
            ended(Outcome::OutOfSars, sars, day)
        }
        SarResult::Innocent => end_day(day, sars, scenario),
    })
}

/// `max_sars` minus the SARs filed.
fn sars_left(sars: &[Sar], scenario: &Scenario) -> u8 {
    let filed = u8::try_from(sars.len()).unwrap_or(u8::MAX);
    scenario.rules.max_sars.saturating_sub(filed)
}

/// The illegal SARs (DESIGN.md §4): too early, an unknown client, a cleared client.
fn check_sar(
    day: Day,
    sars: &[Sar],
    client: &ClientId,
    scenario: &Scenario,
) -> Result<(), Rejected> {
    let first_sar_day = scenario.rules.first_sar_day;
    if day < first_sar_day {
        return Err(Rejected::SarTooEarly { day, first_sar_day });
    }
    if scenario.client(client).is_none() {
        return Err(Rejected::UnknownClient(client.clone()));
    }
    // A game still playing holds only wrong SARs, so every client in it is cleared.
    if sars.iter().any(|sar| &sar.client == client) {
        return Err(Rejected::ClientCleared(client.clone()));
    }
    Ok(())
}
