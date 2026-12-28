//! The game state machine (DESIGN.md §6.1).
//!
//! The state is only what the player did. The launderer and *k* stay in the scenario, so a
//! state can be stored, logged and replayed without holding hidden information.

use scenario::{ClientId, Day, GuideDecision, GuideStep, Scenario};
use thiserror::Error;

use crate::{Action, Decision, DecisionKind, Outcome, SarResult};

/// A game: playing on a day, or ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Game {
    Playing {
        day: Day,
        decisions: Vec<Decided>,
    },
    Ended {
        outcome: Outcome,
        decisions: Vec<Decided>,
        last_day: Day,
    },
}

/// A close or a SAR, taken at the end of `day`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decided {
    pub day: Day,
    pub client: ClientId,
    pub kind: DecisionKind,
    pub reason: String,
}

/// Why an action was refused. Nothing is applied or stored (`422`).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum Rejected {
    #[error("there is no client {0}")]
    UnknownClient(ClientId),
    #[error("client {0} was closed or cleared on an earlier day")]
    Resolved(ClientId),
    #[error("client {0} has more than one decision")]
    Twice(ClientId),
    #[error("only one SAR can be filed a day")]
    TwoSars,
    #[error("a day can't close every open client: keep one open or file a SAR")]
    ClosesEveryone,
    #[error("the decision on client {0} needs a reason")]
    BlankReason(ClientId),
    #[error("the game has ended")]
    GameEnded,
    #[error("guided practice takes the guide's decisions only")]
    OffGuide,
}

impl Game {
    /// A new game: open at the end of the scenario's opening day, no decisions.
    pub fn start(scenario: &Scenario) -> Self {
        Game::Playing {
            day: scenario.opening_day(),
            decisions: Vec::new(),
        }
    }

    /// The number of actions applied so far (the `ETag`). Every action but giving up moves the
    /// day on, and every ending action counts once, so the state carries it.
    pub fn version(&self, scenario: &Scenario) -> u32 {
        let opening_day = scenario.opening_day();
        match self {
            Game::Playing { day, .. } => u32::from(*day - opening_day),
            Game::Ended { last_day, .. } => u32::from(*last_day - opening_day) + 1,
        }
    }

    /// SARs the player can still file: the scenario's `max_sars` minus the SARs filed.
    pub fn sars_left(&self, scenario: &Scenario) -> u8 {
        sars_left(self.shown().1, scenario)
    }

    /// The day a view of this game shows up to (today, or the last day played) and the
    /// decisions taken.
    pub(crate) fn shown(&self) -> (Day, &[Decided]) {
        match self {
            Game::Playing { day, decisions } => (*day, decisions),
            Game::Ended {
                last_day,
                decisions,
                ..
            } => (*last_day, decisions),
        }
    }
}

impl Decided {
    /// A SAR's result: whether its client is the launderer. `None` for a close.
    pub fn sar_result(&self, scenario: &Scenario) -> Option<SarResult> {
        (self.kind == DecisionKind::Sar).then(|| {
            if self.client == scenario.answer.launderer {
                SarResult::Launderer
            } else {
                SarResult::Innocent
            }
        })
    }
}

/// Apply one action to a game. A rejected action changes nothing.
pub fn apply(game: &Game, action: Action, scenario: &Scenario) -> Result<Game, Rejected> {
    let Game::Playing { day, decisions } = game else {
        return Err(Rejected::GameEnded);
    };
    if let Some(steps) = scenario.guide_steps(*day)
        && !follows(&action, steps)
    {
        return Err(Rejected::OffGuide);
    }
    match action {
        Action::EndDay { decisions: batch } => end_day(*day, decisions, batch, scenario),
        Action::GiveUp {} => Ok(ended(Outcome::GaveUp, decisions.clone(), *day)),
    }
}

/// Whether `action` ends the day with the decisions of the guide's `steps`, in any order. Nothing
/// else moves guided practice on, so everyone takes the same path (DESIGN.md §6.10).
fn follows(action: &Action, steps: &[GuideStep]) -> bool {
    let Action::EndDay { decisions } = action else {
        return false;
    };
    let guided: Vec<Decision> = steps.iter().filter_map(guided_decision).collect();
    decisions.len() == guided.len() && guided.iter().all(|d| decisions.contains(d))
}

/// The close or SAR a step makes. Keeping watch isn't sent.
fn guided_decision(step: &GuideStep) -> Option<Decision> {
    let (decision, reason) = match step.decision.as_ref()? {
        GuideDecision::Edd {} => return None,
        GuideDecision::Close { reason } => (DecisionKind::Close, reason),
        GuideDecision::Sar { reason } => (DecisionKind::Sar, reason),
    };
    Some(Decision {
        client: step.client.clone()?,
        decision,
        reason: reason.clone(),
    })
}

/// Rebuild a game from its stored actions, stopping at the first one that is rejected.
pub fn replay(scenario: &Scenario, actions: &[Action]) -> Result<Game, Rejected> {
    actions
        .iter()
        .try_fold(Game::start(scenario), |game, action| {
            apply(&game, action.clone(), scenario)
        })
}

/// The last day of play: the day before the cash-out (*k* − 1).
pub(crate) fn last_day(scenario: &Scenario) -> Day {
    scenario.answer.cash_out_day - 1
}

/// The day ends with its batch: checked whole, recorded whole, then DESIGN.md §6.1's rows tried
/// in order.
fn end_day(
    day: Day,
    earlier: &[Decided],
    batch: Vec<Decision>,
    scenario: &Scenario,
) -> Result<Game, Rejected> {
    check_batch(earlier, &batch, scenario)?;
    let mut decisions = earlier.to_vec();
    decisions.extend(batch.into_iter().map(|d| Decided {
        day,
        client: d.client,
        kind: d.decision,
        reason: d.reason,
    }));
    let outcome = outcome(day, &decisions[earlier.len()..], &decisions, scenario);
    Ok(match outcome {
        Some(outcome) => ended(outcome, decisions, day),
        None => Game::Playing {
            day: day + 1,
            decisions,
        },
    })
}

/// How the day's batch ends the game, if it does: DESIGN.md §6.1's rows in order. `today` is the
/// batch as recorded, the tail of `decisions`. A close says nothing until the game ends, and then
/// the verdict says what it did.
fn outcome(
    day: Day,
    today: &[Decided],
    decisions: &[Decided],
    scenario: &Scenario,
) -> Option<Outcome> {
    let launderer = &scenario.answer.launderer;
    let on_launderer = |kind| {
        decisions
            .iter()
            .any(|d| d.kind == kind && &d.client == launderer)
    };
    if on_launderer(DecisionKind::Sar) {
        return Some(Outcome::Caught);
    }
    let out_of_sars =
        today.iter().any(|d| d.kind == DecisionKind::Sar) && sars_left(decisions, scenario) == 0;
    // Nobody is left open only after a wrong SAR on the last open client, since a day can't
    // close them all: the launderer was closed on an earlier day.
    let nobody_open = decisions.len() == scenario.clients.len();
    if on_launderer(DecisionKind::Close)
        && (out_of_sars || nobody_open || day >= last_day(scenario))
    {
        Some(Outcome::ClosedLaunderer)
    } else if out_of_sars {
        Some(Outcome::OutOfSars)
    } else if day >= last_day(scenario) {
        Some(Outcome::MoneyGone)
    } else {
        None
    }
}

fn ended(outcome: Outcome, decisions: Vec<Decided>, last_day: Day) -> Game {
    Game::Ended {
        outcome,
        decisions,
        last_day,
    }
}

/// DESIGN.md §6.1's checks on a day's batch, row by row in order, then the batch's SARs, then
/// that it leaves a client open or files a SAR.
/// The 500-character cap is the request's, not the state machine's.
fn check_batch(
    earlier: &[Decided],
    batch: &[Decision],
    scenario: &Scenario,
) -> Result<(), Rejected> {
    for (i, decision) in batch.iter().enumerate() {
        let client = &decision.client;
        if scenario.client(client).is_none() {
            return Err(Rejected::UnknownClient(client.clone()));
        }
        // A game still playing holds only decisions that resolved their client.
        if earlier.iter().any(|d| &d.client == client) {
            return Err(Rejected::Resolved(client.clone()));
        }
        if batch[..i].iter().any(|d| &d.client == client) {
            return Err(Rejected::Twice(client.clone()));
        }
        if decision.reason.trim().is_empty() {
            return Err(Rejected::BlankReason(client.clone()));
        }
    }
    let sars = batch
        .iter()
        .filter(|d| d.decision == DecisionKind::Sar)
        .count();
    if sars > 1 {
        return Err(Rejected::TwoSars);
    }
    // Closing every open client would end the game with no catch possible.
    if sars == 0 && earlier.len() + batch.len() == scenario.clients.len() {
        return Err(Rejected::ClosesEveryone);
    }
    Ok(())
}

/// `max_sars` minus the SARs filed.
fn sars_left(decisions: &[Decided], scenario: &Scenario) -> u8 {
    scenario
        .rules
        .max_sars
        .saturating_sub(sars_filed(decisions))
}

/// The number of SARs filed.
pub(crate) fn sars_filed(decisions: &[Decided]) -> u8 {
    let filed = decisions
        .iter()
        .filter(|d| d.kind == DecisionKind::Sar)
        .count();
    u8::try_from(filed).unwrap_or(u8::MAX)
}
