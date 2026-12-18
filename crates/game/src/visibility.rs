//! What the bank can see on a day: released transactions, counterparties and computed facts
//! (DESIGN.md §6.5, DECISIONS.md "Contract (M0)").
//!
//! Everything here reads only `scenario.transactions` and `scenario.accounts`, never
//! `scenario.answer`, so hidden hops and their accounts can't appear.

use std::collections::{HashMap, HashSet};

use scenario::{Account, AccountId, Currency, Day, Holder, Scenario, Txn, Weekday};

use crate::view::{ClientDaily, CounterpartyView, DailyTotals, DayInfo, Facts, FirstSeen, TxnView};

/// Everything the bank can see through a day: the released transactions, the external
/// counterparties in them and the facts computed from them.
#[derive(Debug, Clone, PartialEq)]
pub struct Visible {
    pub transactions: Vec<TxnView>,
    /// External accounts, in order of first appearance. Clients' accounts are never here.
    pub counterparties: Vec<CounterpartyView>,
    pub facts: Facts,
}

/// What the bank can see through `day`: one release and one walk over it.
pub fn visible(scenario: &Scenario, day: Day) -> Visible {
    let transactions = released(scenario, day);
    let mut walk = Walk::new(scenario, day);
    for txn in &transactions {
        walk.add(txn);
    }
    let (counterparties, facts) = walk.finish();
    Visible {
        transactions,
        counterparties,
        facts,
    }
}

/// The transactions of days 1 to `day`, in (day, minute, ID) order, with USD equivalents.
///
/// `scenario` must have come through the loader ([`scenario::from_json`] or
/// [`scenario::load_file`]), which sorts the transactions: the release is then a prefix of the
/// scenario's list, found by binary search. A scenario built or edited in memory skips that sort,
/// and an unsorted list gives a wrong release, possibly with future days in it. Code that builds
/// a scenario itself, such as the extractor before running heuristic baselines, writes it out
/// and loads it back first. Debug builds check the order and panic if it's wrong.
pub fn released(scenario: &Scenario, day: Day) -> Vec<TxnView> {
    // An owned key, so the check has no comparison of its own to get wrong. Debug builds only:
    // it's a pass over every transaction on each call.
    debug_assert!(
        scenario
            .transactions
            .is_sorted_by_key(|t| (t.day, t.minute, t.id.clone())),
        "transactions aren't in (day, minute, ID) order: the scenario must have come through the loader"
    );
    let end = scenario.transactions.partition_point(|t| t.day <= day);
    scenario.transactions[..end]
        .iter()
        .map(|t| txn_view(scenario, t))
        .collect()
}

/// One pass over the released transactions, in release order, so totals are summed in a fixed
/// order. A transaction with both sides in one client's accounts counts as neither money in
/// nor money out, and adds no counterparty.
struct Walk<'a> {
    scenario: &'a Scenario,
    day: Day,
    /// For each client account, its holder's index in `scenario.clients`.
    owners: HashMap<&'a AccountId, usize>,
    /// Per client, one entry per day.
    daily: Vec<Vec<DailyTotals>>,
    /// Per client, each counterparty the first time it appears.
    first_seen: Vec<Vec<FirstSeen>>,
    met: HashSet<(usize, AccountId)>,
    /// Every counterparty account, clients' included, in order of first appearance.
    order: Vec<AccountId>,
    in_order: HashSet<AccountId>,
}

impl<'a> Walk<'a> {
    fn new(scenario: &'a Scenario, day: Day) -> Self {
        let clients = scenario.clients.len();
        Walk {
            scenario,
            day,
            owners: client_owners(scenario),
            daily: vec![(1..=day).map(zero_totals).collect(); clients],
            first_seen: vec![Vec::new(); clients],
            met: HashSet::new(),
            order: Vec::new(),
            in_order: HashSet::new(),
        }
    }

    fn add(&mut self, txn: &TxnView) {
        let from = self.owners.get(&txn.from).copied();
        let to = self.owners.get(&txn.to).copied();
        if from == to {
            // Internal to one client. (Touching no client at all is refused by lint.)
            return;
        }
        let day = usize::from(txn.day) - 1;
        if let Some(client) = to {
            self.daily[client][day].money_in_usd += txn.usd_received;
            self.meet(client, &txn.from, txn.day);
        }
        if let Some(client) = from {
            self.daily[client][day].money_out_usd += txn.usd_paid;
            self.meet(client, &txn.to, txn.day);
        }
    }

    fn meet(&mut self, client: usize, account: &AccountId, day: Day) {
        if self.met.insert((client, account.clone())) {
            self.first_seen[client].push(FirstSeen {
                client: self.scenario.clients[client].id.clone(),
                counterparty: account.clone(),
                day,
            });
        }
        if self.in_order.insert(account.clone()) {
            self.order.push(account.clone());
        }
    }

    fn finish(self) -> (Vec<CounterpartyView>, Facts) {
        let scenario = self.scenario;
        let accounts: HashMap<&AccountId, &Account> =
            scenario.accounts.iter().map(|a| (&a.id, a)).collect();
        let counterparties = self
            .order
            .iter()
            .filter_map(|id| accounts.get(id))
            .filter_map(|account| counterparty_view(scenario, account))
            .collect();
        let daily = scenario
            .clients
            .iter()
            .zip(self.daily)
            .map(|(client, mut days)| {
                accumulate_net_flow(&mut days);
                ClientDaily {
                    client: client.id.clone(),
                    days,
                }
            })
            .collect();
        let facts = Facts {
            days: days(scenario, self.day),
            daily,
            first_seen: self.first_seen.into_iter().flatten().collect(),
        };
        (counterparties, facts)
    }
}

/// Days 1 to `day`, with their weekday.
fn days(scenario: &Scenario, day: Day) -> Vec<DayInfo> {
    (1..=day)
        .map(|d| DayInfo {
            day: d,
            weekday: weekday(scenario.case.day1_weekday, d),
        })
        .collect()
}

fn txn_view(scenario: &Scenario, t: &Txn) -> TxnView {
    TxnView {
        id: t.id.clone(),
        day: t.day,
        minute: t.minute,
        from: t.from.clone(),
        to: t.to.clone(),
        amount_paid: t.amount_paid,
        currency_paid: t.currency_paid,
        amount_received: t.amount_received,
        currency_received: t.currency_received,
        usd_paid: t.amount_paid * usd_rate(scenario, t.currency_paid),
        usd_received: t.amount_received * usd_rate(scenario, t.currency_received),
        format: t.format,
        reference: t.reference.clone(),
        // Alerts depend on who is still open: the view adds them.
        alerts: Vec::new(),
    }
}

/// Lint guarantees a rate for every currency used (DECISIONS.md "Contract (M0)").
pub(crate) fn usd_rate(scenario: &Scenario, currency: Currency) -> f64 {
    scenario
        .usd_rates
        .get(&currency)
        .copied()
        .unwrap_or(f64::NAN)
}

/// An external account as the player sees it; `None` for a client's account.
fn counterparty_view(scenario: &Scenario, account: &Account) -> Option<CounterpartyView> {
    let Holder::External { name } = &account.holder else {
        return None;
    };
    let bank = scenario.banks.iter().find(|b| b.id == account.bank);
    Some(CounterpartyView {
        account: account.id.clone(),
        name: name.clone(),
        number: account.number.clone(),
        bank_name: bank.map(|b| b.name.clone()).unwrap_or_default(),
    })
}

/// For each client account, its holder's index in `scenario.clients`.
fn client_owners(scenario: &Scenario) -> HashMap<&AccountId, usize> {
    let index: HashMap<_, usize> = scenario
        .clients
        .iter()
        .enumerate()
        .map(|(i, c)| (&c.id, i))
        .collect();
    scenario
        .accounts
        .iter()
        .filter_map(|a| match &a.holder {
            Holder::Client { client } => Some((&a.id, *index.get(client)?)),
            Holder::External { .. } => None,
        })
        .collect()
}

fn zero_totals(day: Day) -> DailyTotals {
    DailyTotals {
        day,
        money_in_usd: 0.0,
        money_out_usd: 0.0,
        net_flow_usd: 0.0,
    }
}

/// Net flow is money in minus money out, summed from day 1.
fn accumulate_net_flow(totals: &mut [DailyTotals]) {
    let mut net = 0.0;
    for entry in totals {
        net += entry.money_in_usd - entry.money_out_usd;
        entry.net_flow_usd = net;
    }
}

const WEEK: [Weekday; 7] = [
    Weekday::Monday,
    Weekday::Tuesday,
    Weekday::Wednesday,
    Weekday::Thursday,
    Weekday::Friday,
    Weekday::Saturday,
    Weekday::Sunday,
];

/// The weekday of `day`, counting from day 1's.
fn weekday(day1: Weekday, day: Day) -> Weekday {
    let start = WEEK.iter().position(|w| *w == day1).unwrap_or(0);
    WEEK[(start + usize::from(day) - 1) % WEEK.len()]
}
