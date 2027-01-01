//! Building the game view (DESIGN.md §6.5) from a game and its scenario.
//!
//! Work that depends only on the scenario (the case header, the client cards, the queue's alerts,
//! what each alert counted) is done once, in [`Prepared::new`]. Each request does only what depends
//! on the game.

use std::collections::{BTreeMap, HashMap};

use scenario::queue::{Alerts, Turn};
use scenario::{AlertId, BankId, ClientId, Day, GuideStep, Holder, Minute, Scenario, TxnId};

use crate::alerts::{alert_views, tag_transactions};
use crate::state::{last_day, reported_on, reports_filed};
use crate::view::{AccountView, CaseHeader, ClientView, Facts, GameView, Status};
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

/// Everything the player can see of `game`, which has had `version` actions applied: the client in
/// front of them and nobody else. Before the day starts, and once the game has ended, nobody is.
/// It holds nothing hidden: no launderer, labels, cash-out day, future days or other clients.
pub fn build_view(prepared: &Prepared, game_id: &GameId, version: u32, game: &Game) -> GameView {
    let scenario = &prepared.scenario;
    let turns = game.turns();
    let (day, front) = match game {
        Game::Playing { day, started, .. } => {
            let in_front = || prepared.queue.front(*day, turns);
            (*day, started.then(in_front).flatten())
        }
        Game::Ended { last_day, .. } => (*last_day, None),
    };
    let unsettled: Vec<&AlertId> = front
        .into_iter()
        .flat_map(|client| prepared.queue.unsettled(client, day, turns))
        .collect();
    let Visible {
        mut transactions,
        counterparties,
        facts,
    } = visible_to(scenario, day, front.as_slice());
    let (counted, first_seen) = (&prepared.counted, &facts.first_seen);
    let alerts = alert_views(scenario, counted, day, &unsettled, first_seen);
    tag_transactions(&mut transactions, &alerts);
    GameView {
        game_id: game_id.clone(),
        version,
        case: prepared.header.clone(),
        status: status(prepared, game, &facts),
        news: news(prepared, game),
        client: front.and_then(|id| prepared.client(id)),
        past: front.map_or_else(Vec::new, |id| past(id, turns, day)),
        alerts,
        counterparties,
        transactions,
        facts,
        guide: guide(scenario, day, front),
    }
}

/// The guide's steps for the client in `front` on `day`, in guided practice.
fn guide(scenario: &Scenario, day: Day, front: Option<&ClientId>) -> Option<Vec<GuideStep>> {
    let steps = scenario.guide_steps(day)?.iter();
    Some(
        steps
            .filter(|s| Some(&s.client) == front)
            .cloned()
            .collect(),
    )
}

/// Playing with how many are waiting and the reports left, or ended with the verdict. `facts` are
/// the view's, for today's weekday.
fn status(prepared: &Prepared, game: &Game, facts: &Facts) -> Status {
    let scenario = &prepared.scenario;
    match game {
        Game::Playing {
            day,
            started,
            turns,
        } => {
            let to_see = waiting(prepared, *day, turns);
            Status::Playing {
                day: *day,
                // `visible_to` worked out every day's weekday, through today: today's is the last.
                weekday: facts.days[facts.days.len() - 1].weekday,
                started: *started,
                // The one in front has been called in.
                waiting: if *started { to_see - 1 } else { to_see },
                reports_left: scenario.rules.max_sars - reports_filed(turns),
                can_report: !reported_on(*day, turns),
            }
        }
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

/// How many in `day`'s queue the player hasn't decided on that day.
fn waiting(prepared: &Prepared, day: Day, turns: &[Turn]) -> usize {
    let seen = turns.iter().filter(|t| t.day == day).count();
    prepared.queue.queue(day, turns).len() - seen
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
