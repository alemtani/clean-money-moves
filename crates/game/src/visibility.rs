//! What the bank can see on a day: released transactions, counterparties and computed facts
//! (DESIGN.md §6.5, DECISIONS.md "Contract (M0)").
//!
//! Everything here reads only `scenario.transactions` and `scenario.accounts`, never
//! `scenario.answer`, so hidden hops and their accounts can't appear.

use std::collections::{HashMap, HashSet};

use scenario::{Account, AccountId, ClientId, Currency, Day, Holder, Scenario, Txn, Weekday};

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

/// What the bank can see through `day`, every client open: one release and one walk over it.
pub fn visible(scenario: &Scenario, day: Day) -> Visible {
    let every: Vec<&ClientId> = scenario.clients.iter().map(|c| &c.id).collect();
    visible_to(scenario, day, &every)
}

/// What the player sees through `day` with only the `open` clients still on tabs (DESIGN.md
/// §6.5): transactions with a side in an open client's accounts, facts for open clients, and a
/// resolved client's accounts as counterparties under the client's name.
pub fn visible_to(scenario: &Scenario, day: Day, open: &[&ClientId]) -> Visible {
    let mut walk = Walk::new(scenario, day, open);
    let transactions: Vec<TxnView> = released(scenario, day)
        .into_iter()
        .filter(|txn| walk.add(txn))
        .collect();
    let (counterparties, facts) = walk.finish();
    Visible {
        transactions,
        counterparties,
        facts,
    }
}

/// The transactions of days 1 to `day`, in (day, minute, ID) order, with home-currency equivalents.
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
    /// For each open client's account, its holder's index in `scenario.clients`.
    owners: HashMap<&'a AccountId, usize>,
    /// Per client, whether it's open.
    open: Vec<bool>,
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
    fn new(scenario: &'a Scenario, day: Day, open: &[&ClientId]) -> Self {
        let clients = scenario.clients.len();
        let open: Vec<bool> = scenario
            .clients
            .iter()
            .map(|c| open.contains(&&c.id))
            .collect();
        let mut owners = client_owners(scenario);
        owners.retain(|_, client| open[*client]);
        Walk {
            scenario,
            day,
            owners,
            open,
            daily: vec![(1..=day).map(zero_totals).collect(); clients],
            first_seen: vec![Vec::new(); clients],
            met: HashSet::new(),
            order: Vec::new(),
            in_order: HashSet::new(),
        }
    }

    /// Counts `txn` in; `false` if it has no side in an open client's accounts, so isn't shown.
    fn add(&mut self, txn: &TxnView) -> bool {
        let from = self.owners.get(&txn.from).copied();
        let to = self.owners.get(&txn.to).copied();
        if from == to {
            // Internal to one open client, or touching none.
            return from.is_some();
        }
        let day = usize::from(txn.day) - 1;
        if let Some(client) = to {
            self.daily[client][day].money_in_home += txn.home_received;
            self.meet(client, &txn.from, txn.day);
        }
        if let Some(client) = from {
            self.daily[client][day].money_out_home += txn.home_paid;
            self.meet(client, &txn.to, txn.day);
        }
        true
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
            .filter_map(|account| counterparty_view(scenario, account, &self.owners))
            .collect();
        let open = &self.open;
        let daily = scenario
            .clients
            .iter()
            .zip(self.daily)
            .enumerate()
            .filter(|(i, _)| open[*i])
            .map(|(_, (client, days))| ClientDaily {
                client: client.id.clone(),
                days,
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
        home_paid: to_home(scenario, t.amount_paid, t.currency_paid),
        home_received: to_home(scenario, t.amount_received, t.currency_received),
        format: t.format,
        reference: t.reference.clone(),
        // Alerts depend on who is still open: the view adds them.
        alerts: Vec::new(),
    }
}

/// `amount` of `currency` in the bank's home currency; an amount already in it is unchanged.
pub(crate) fn to_home(scenario: &Scenario, amount: f64, currency: Currency) -> f64 {
    // The rates divide first, so the home currency converts at exactly 1.
    amount * (usd_rate(scenario, currency) / usd_rate(scenario, scenario.case.home_currency))
}

/// A USD amount, which is what the alert rules measure in, in the bank's home currency.
pub(crate) fn usd_to_home(scenario: &Scenario, usd: f64) -> f64 {
    usd / usd_rate(scenario, scenario.case.home_currency)
}

/// Lint guarantees a rate for the home currency and every currency used (DECISIONS.md "Contract (M0)").
fn usd_rate(scenario: &Scenario, currency: Currency) -> f64 {
    scenario
        .usd_rates
        .get(&currency)
        .copied()
        .unwrap_or(f64::NAN)
}

/// An account as the player sees it as a counterparty: an external one by its holder's name, a
/// resolved client's by the client's. `None` for an open client's account, which has its tab.
fn counterparty_view(
    scenario: &Scenario,
    account: &Account,
    open: &HashMap<&AccountId, usize>,
) -> Option<CounterpartyView> {
    if open.contains_key(&account.id) {
        return None;
    }
    let name = match &account.holder {
        Holder::External { name } => name,
        Holder::Client { client } => &scenario.client(client)?.name,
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
        money_in_home: 0.0,
        money_out_home: 0.0,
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
pub(crate) fn weekday(day1: Weekday, day: Day) -> Weekday {
    let start = WEEK.iter().position(|w| *w == day1).unwrap_or(0);
    WEEK[(start + usize::from(day) - 1) % WEEK.len()]
}
