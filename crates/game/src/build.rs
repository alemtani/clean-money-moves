//! Building the game view (DESIGN.md §6.5) from a game and its scenario.
//!
//! Work that depends only on the scenario (the case header, the client cards, what each alert
//! counted) is done once, in [`Prepared::new`]. Each request does only what depends on the game: one
//! [`visible_to`] call for the day and the open clients, and the status, SARs, banner and resolved
//! clients from the state.

use std::collections::{BTreeMap, HashMap};

use scenario::{AlertId, BankId, ClientId, Day, GuideStep, Holder, Minute, Scenario, TxnId};

use crate::alerts::{alert_views, tag_transactions};
use crate::state::last_day;
use crate::view::{
    AccountView, CaseHeader, ClientView, Facts, GameView, ResolvedView, SarBanner, SarView, Status,
};
use crate::{Decided, DecisionKind, Game, GameId, Outcome, SarResult, Visible, visible_to};

/// A scenario with the parts of the view that depend only on it, built once per scenario
/// version. The server keeps one per loaded scenario.
#[derive(Debug)]
pub struct Prepared {
    scenario: Scenario,
    header: CaseHeader,
    clients: Vec<ClientView>,
    /// See [`scenario::alerts::counted`].
    counted: HashMap<AlertId, BTreeMap<Day, Vec<TxnId>>>,
}

impl Prepared {
    /// `scenario` must have come through the loader (see [`crate::released`]).
    pub fn new(scenario: Scenario) -> Self {
        Prepared {
            header: case_header(&scenario),
            clients: client_views(&scenario),
            counted: scenario::alerts::counted(&scenario),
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

/// Everything the player can see of `game`, which has had `version` actions applied. Before the
/// game ends this holds nothing hidden: no launderer, labels, cash-out day or future days. Once it
/// has ended it shows days 1 to the last day played and the verdict; the rest is the debrief's.
pub fn build_view(prepared: &Prepared, game_id: &GameId, version: u32, game: &Game) -> GameView {
    let scenario = &prepared.scenario;
    let (day, decisions) = game.shown();
    let resolved = resolved(scenario, decisions);
    let clients: Vec<ClientView> = prepared
        .clients
        .iter()
        .filter(|c| !resolved.iter().any(|r| r.client == c.id))
        .cloned()
        .collect();
    let open: Vec<&ClientId> = clients.iter().map(|c| &c.id).collect();
    let Visible {
        mut transactions,
        counterparties,
        facts,
    } = visible_to(scenario, day, &open);
    let alerts = alert_views(scenario, &prepared.counted, day, &open, &facts.first_seen);
    tag_transactions(&mut transactions, &alerts);
    GameView {
        game_id: game_id.clone(),
        version,
        case: prepared.header.clone(),
        status: status(game, scenario, &facts),
        sars: sar_views(scenario, decisions),
        banner: banner(game, scenario),
        clients,
        resolved,
        alerts,
        counterparties,
        transactions,
        facts,
        guide: guide(game, scenario),
    }
}

/// Today's steps in guided practice.
fn guide(game: &Game, scenario: &Scenario) -> Option<Vec<GuideStep>> {
    match game {
        Game::Playing { day, .. } => scenario.guide_steps(*day).map(<[_]>::to_vec),
        Game::Ended { .. } => None,
    }
}

/// Playing with today's SAR options, or ended with the verdict. `facts` are the view's,
/// for today's weekday.
fn status(game: &Game, scenario: &Scenario, facts: &Facts) -> Status {
    match game {
        Game::Playing { day, .. } => Status::Playing {
            day: *day,
            // `visible` worked out every day's weekday, through today: today's is the last.
            weekday: facts.days[facts.days.len() - 1].weekday,
            sars_left: game.sars_left(scenario),
        },
        Game::Ended {
            outcome, last_day, ..
        } => Status::Ended {
            outcome: *outcome,
            last_day: *last_day,
            verdict: (*outcome).into(),
            near_miss: near_miss(scenario, *outcome, *last_day),
        },
    }
}

/// How close the cash-out was, when the game was caught on the last day of play (DESIGN.md §2.1).
fn near_miss(scenario: &Scenario, outcome: Outcome, ended_on: Day) -> Option<String> {
    if outcome != Outcome::Caught || ended_on != last_day(scenario) {
        return None;
    }
    let due_out = cash_out_minute(scenario);
    Some(format!(
        "Your SAR went in at close of business on day {ended_on}. \
         The last payment was due out at {:02}:{:02}.",
        due_out / 60,
        due_out % 60
    ))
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

/// The SARs among the decisions, in filing order, with their results.
pub(crate) fn sar_views(scenario: &Scenario, decisions: &[Decided]) -> Vec<SarView> {
    (1..)
        .zip(
            decisions
                .iter()
                .filter_map(|d| Some((d, d.sar_result(scenario)?))),
        )
        .map(|(index, (d, result))| SarView {
            index,
            day: d.day,
            client: d.client.clone(),
            result,
            reason: d.reason.clone(),
        })
        .collect()
}

/// Clients closed, or cleared by a wrong SAR, in decision order. A SAR on the launderer ends the
/// game without resolving its client; a close on the launderer resolves it like any other.
fn resolved(scenario: &Scenario, decisions: &[Decided]) -> Vec<ResolvedView> {
    decisions
        .iter()
        .filter_map(|d| {
            if d.sar_result(scenario) == Some(SarResult::Launderer) {
                return None;
            }
            Some(ResolvedView {
                client: d.client.clone(),
                name: scenario.client(&d.client)?.name.clone(),
                day: d.day,
                reason: d.reason.clone(),
            })
        })
        .collect()
}

/// The result of the SAR filed last night: at the end of yesterday, or of the day the game ended.
fn banner(game: &Game, scenario: &Scenario) -> Option<SarBanner> {
    let (last_night, decisions) = match game {
        Game::Playing { day, decisions } => (day - 1, decisions),
        Game::Ended {
            last_day,
            decisions,
            ..
        } => (*last_day, decisions),
    };
    let sar = decisions
        .iter()
        .find(|d| d.day == last_night && d.kind == DecisionKind::Sar)?;
    let result = sar.sar_result(scenario)?;
    let name = &scenario.client(&sar.client)?.name;
    let text = match result {
        SarResult::Innocent => format!("Your SAR on {name} came back clean."),
        SarResult::Launderer => {
            format!("Your SAR on {name} came back: they're the launderer.")
        }
    };
    Some(SarBanner { result, text })
}

/// `client`'s name. Lint guarantees every client named is in the scenario.
pub(crate) fn client_name<'a>(scenario: &'a Scenario, client: &ClientId) -> &'a str {
    scenario.client(client).map_or("", |c| &c.name)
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
