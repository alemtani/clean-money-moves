//! Building the game view (DESIGN.md §6.5) from a game and its scenario.
//!
//! Work that depends only on the scenario (the case header, the client cards, the queue's alerts,
//! what each alert counted) is done once, in [`Prepared::new`]. Each request does only what depends
//! on the game.

use std::collections::{BTreeMap, HashMap};

use scenario::queue::{Alerts, Turn};
use scenario::{AlertId, BankId, ClientId, Day, GuideStep, Holder, Minute, Scenario, TxnId};

use crate::alerts::{alert_views, tag_transactions};
use crate::state::{last_day, reports_filed};
use crate::view::{AccountView, CaseHeader, ClientView, GameView, QueuedClient, Status};
use crate::visibility::weekday;
use crate::words::{news, past};
use crate::{Game, GameId, Outcome, Visible, visible_to};

/// A scenario with the parts of the view that depend only on it, built once per scenario
/// version. The server keeps one per loaded scenario.
#[derive(Debug)]
pub struct Prepared {
    scenario: Scenario,
    header: CaseHeader,
    clients: Vec<ClientView>,
    queue: Alerts,
    /// See [`scenario::alerts::counted`].
    counted: HashMap<AlertId, BTreeMap<Day, Vec<TxnId>>>,
}

impl Prepared {
    /// `scenario` must have come through the loader (see [`crate::released`]).
    pub fn new(scenario: Scenario) -> Self {
        Prepared {
            header: case_header(&scenario),
            clients: client_views(&scenario),
            queue: Alerts::new(&scenario),
            counted: scenario::alerts::counted(&scenario),
            scenario,
        }
    }

    pub fn scenario(&self) -> &Scenario {
        &self.scenario
    }

    /// The scenario's alerts as the queue needs them.
    pub(crate) fn queue(&self) -> &Alerts {
        &self.queue
    }

    /// A client's card, name and accounts.
    pub(crate) fn client(&self, id: &ClientId) -> Option<ClientView> {
        self.clients.iter().find(|c| c.id == *id).cloned()
    }

    /// The case header every view of this scenario carries; also what the case list shows.
    pub fn header(&self) -> &CaseHeader {
        &self.header
    }
}

/// Everything the player can see of `game`, which has had `version` actions applied: the day's whole
/// queue, so no client waits for the network. It holds nothing hidden: no launderer, labels,
/// cash-out day, future days or clients who aren't in the queue.
pub fn build_view(prepared: &Prepared, game_id: &GameId, version: u32, game: &Game) -> GameView {
    let scenario = &prepared.scenario;
    let (queue, guide) = match game {
        Game::Playing { day, turns } => {
            let clients = prepared.queue.queue(*day, turns).into_iter();
            (
                clients
                    .filter_map(|id| queued(prepared, id, *day, turns))
                    .collect(),
                scenario.guide_steps(*day).map(<[GuideStep]>::to_vec),
            )
        }
        Game::Ended { .. } => (Vec::new(), scenario.is_practice().then(Vec::new)),
    };
    GameView {
        game_id: game_id.clone(),
        version,
        case: prepared.header.clone(),
        status: status(scenario, game),
        news: news(prepared, game),
        queue,
        guide,
    }
}

/// What the player sees of `id`, in `day`'s queue.
fn queued(prepared: &Prepared, id: &ClientId, day: Day, turns: &[Turn]) -> Option<QueuedClient> {
    let scenario = &prepared.scenario;
    let unsettled: Vec<&AlertId> = prepared.queue.unsettled(id, day, turns).collect();
    let Visible {
        mut transactions,
        counterparties,
        facts,
    } = visible_to(scenario, day, &[id]);
    let (counted, first_seen) = (&prepared.counted, &facts.first_seen);
    let alerts = alert_views(scenario, counted, day, &unsettled, first_seen);
    tag_transactions(&mut transactions, &alerts);
    Some(QueuedClient {
        client: prepared.client(id)?,
        past: past(id, turns),
        alerts,
        counterparties,
        transactions,
        facts,
    })
}

/// Playing with the reports left, or ended with the verdict.
fn status(scenario: &Scenario, game: &Game) -> Status {
    match game {
        Game::Playing { day, turns } => Status::Playing {
            day: *day,
            weekday: weekday(scenario.case.day1_weekday, *day),
            reports_left: scenario.rules.max_sars - reports_filed(turns),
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
        "You reported them on day {ended_on}. The last payment was due out at {:02}:{:02} the next \
         day.",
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
