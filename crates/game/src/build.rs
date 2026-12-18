//! Building the game view (DESIGN.md §6.5) from a game and its scenario.
//!
//! Work that depends only on the scenario (the case header, the client cards) is done once, in
//! [`Prepared::new`]. Each request does only what depends on the game: one [`visible`] call for
//! the day, and the status, SARs, banner and cleared clients from the state.

use scenario::{BankId, ClientId, Day, Holder, Minute, Scenario, VerdictLine};

use crate::alerts::{alert_views, tag_transactions};
use crate::state::last_day;
use crate::view::{
    AccountView, CaseHeader, ClientView, Facts, GameView, SarBanner, SarView, Status,
};
use crate::{Game, GameId, Outcome, Sar, SarResult, Visible, visible};

/// A scenario with the parts of the view that depend only on it, built once per scenario
/// version. The server keeps one per loaded scenario.
#[derive(Debug)]
pub struct Prepared {
    scenario: Scenario,
    header: CaseHeader,
    clients: Vec<ClientView>,
}

impl Prepared {
    /// `scenario` must have come through the loader (see [`crate::released`]).
    pub fn new(scenario: Scenario) -> Self {
        Prepared {
            header: case_header(&scenario),
            clients: client_views(&scenario),
            scenario,
        }
    }

    pub fn scenario(&self) -> &Scenario {
        &self.scenario
    }

    /// The case header every view of this scenario carries; also what the case list shows.
    pub fn header(&self) -> &CaseHeader {
        &self.header
    }
}

/// Everything the player can see of `game`. Before the game ends this holds nothing hidden:
/// no launderer, labels, cash-out day or future days. Once it has ended it shows days 1 to the
/// last day played and the verdict line for the outcome; the rest is the debrief's.
pub fn build_view(prepared: &Prepared, game_id: &GameId, game: &Game) -> GameView {
    let scenario = &prepared.scenario;
    let (day, sars) = game.shown();
    let Visible {
        mut transactions,
        counterparties,
        facts,
    } = visible(scenario, day);
    let cleared = cleared(sars);
    let alerts = alert_views(scenario, day, &cleared);
    tag_transactions(&mut transactions, &alerts);
    GameView {
        game_id: game_id.clone(),
        version: game.version(),
        case: prepared.header.clone(),
        status: status(game, scenario, &facts),
        sars: sar_views(sars),
        cleared,
        banner: banner(game),
        clients: prepared.clients.clone(),
        alerts,
        counterparties,
        transactions,
        facts,
    }
}

/// Playing with today's SAR options, or ended with the verdict line. `facts` are the view's,
/// for today's weekday.
fn status(game: &Game, scenario: &Scenario, facts: &Facts) -> Status {
    match game {
        Game::Playing { day, .. } => Status::Playing {
            day: *day,
            // `visible` worked out every day's weekday, through today: today's is the last.
            weekday: facts.days[facts.days.len() - 1].weekday,
            sars_left: game.sars_left(scenario),
            sar_candidates: game.sar_candidates(scenario),
        },
        Game::Ended {
            outcome, last_day, ..
        } => Status::Ended {
            outcome: *outcome,
            last_day: *last_day,
            verdict: verdict(scenario, *outcome).clone(),
            due_out: due_out(scenario, *outcome, *last_day),
        },
    }
}

/// The cash-out's time, when the game was caught on the last day of play (DESIGN.md §2.1).
fn due_out(scenario: &Scenario, outcome: Outcome, ended_on: Day) -> Option<Minute> {
    if outcome != Outcome::Caught || ended_on != last_day(scenario) {
        return None;
    }
    Some(cash_out_minute(scenario))
}

/// The cash-out transaction's time. Lint guarantees it's in the scenario.
pub(crate) fn cash_out_minute(scenario: &Scenario) -> Minute {
    let answer = &scenario.answer;
    scenario
        .transactions
        .iter()
        .find(|t| t.id == answer.cash_out_txn)
        .map_or(0, |t| t.minute)
}

/// The verdict line for `outcome`.
pub(crate) fn verdict(scenario: &Scenario, outcome: Outcome) -> &VerdictLine {
    let verdicts = &scenario.answer.verdicts;
    match outcome {
        Outcome::Caught => &verdicts.caught,
        Outcome::OutOfSars => &verdicts.out_of_sars,
        Outcome::MoneyGone => &verdicts.money_gone,
        Outcome::GaveUp => &verdicts.gave_up,
    }
}

pub(crate) fn sar_views(sars: &[Sar]) -> Vec<SarView> {
    (1..)
        .zip(sars)
        .map(|(index, sar)| SarView {
            index,
            day: sar.day,
            client: sar.client.clone(),
            result: sar.result,
            reason: sar.reason.clone(),
        })
        .collect()
}

/// Clients a wrong SAR cleared, in filing order.
fn cleared(sars: &[Sar]) -> Vec<ClientId> {
    sars.iter()
        .filter(|sar| sar.result == SarResult::Innocent)
        .map(|sar| sar.client.clone())
        .collect()
}

/// The result of a SAR filed at the end of the previous day, while the game is playing.
fn banner(game: &Game) -> Option<SarBanner> {
    let Game::Playing { day, sars } = game else {
        return None;
    };
    let yesterday: Day = day - 1;
    sars.last()
        .filter(|sar| sar.day == yesterday)
        .map(|sar| SarBanner {
            client: sar.client.clone(),
            result: sar.result,
        })
}

fn bank_name(scenario: &Scenario, bank: &BankId) -> String {
    scenario
        .banks
        .iter()
        .find(|b| &b.id == bank)
        .map(|b| b.name.clone())
        .unwrap_or_default()
}

fn case_header(scenario: &Scenario) -> CaseHeader {
    let case = &scenario.case;
    CaseHeader {
        scenario_id: scenario.id.clone(),
        title: case.title.clone(),
        bank_name: bank_name(scenario, &case.bank),
        country: case.country.clone(),
        home_currency: case.home_currency,
        briefing: case.briefing.clone(),
    }
}

/// Each client with its accounts, in the scenario's order.
fn client_views(scenario: &Scenario) -> Vec<ClientView> {
    scenario
        .clients
        .iter()
        .map(|client| ClientView {
            id: client.id.clone(),
            name: client.name.clone(),
            kind: client.kind,
            category: client.category.clone(),
            description: client.description.clone(),
            word_on_street: client.word_on_street.clone(),
            expected: client.expected.clone(),
            accounts: account_views(scenario, &client.id),
        })
        .collect()
}

/// `client`'s accounts, in the scenario's order.
fn account_views(scenario: &Scenario, client: &ClientId) -> Vec<AccountView> {
    scenario
        .accounts
        .iter()
        .filter_map(|account| match &account.holder {
            Holder::Client { client: holder } if holder == client => Some(AccountView {
                id: account.id.clone(),
                number: account.number.clone(),
                bank_name: bank_name(scenario, &account.bank),
            }),
            _ => None,
        })
        .collect()
}
