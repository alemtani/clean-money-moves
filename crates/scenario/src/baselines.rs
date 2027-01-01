//! Heuristic baselines (PRD §6): simple strategies that SAR the client with the highest score on
//! days 1 to *d*. A scenario is too easy if any baseline that [gates](Baseline::gates) picks the
//! launderer on a SAR day, ties included (DECISIONS.md, "Implementation plan (step 4)", A5).
//!
//! The scenario is assumed to pass lint: a currency without a USD rate panics.

use std::collections::{BTreeMap, HashMap};

use crate::model::{AccountId, ClientId, Day, Holder, PaymentFormat, Scenario, Txn};
use crate::money::approx_eq;

/// A simple strategy: SAR the client with the highest score on days 1 to *d*.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Baseline {
    HighestVolume,
    MostCash,
    MostUniqueCounterparties,
    MostForeignCurrency,
    MostOneOffCounterparties,
    MostAlerts,
}

impl Baseline {
    pub const ALL: [Baseline; 6] = [
        Baseline::HighestVolume,
        Baseline::MostCash,
        Baseline::MostUniqueCounterparties,
        Baseline::MostForeignCurrency,
        Baseline::MostOneOffCounterparties,
        Baseline::MostAlerts,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Baseline::HighestVolume => "highest volume",
            Baseline::MostCash => "most cash",
            Baseline::MostUniqueCounterparties => "most unique counterparties",
            Baseline::MostForeignCurrency => "most foreign currency",
            Baseline::MostOneOffCounterparties => "most one-off counterparties",
            Baseline::MostAlerts => "most alerts",
        }
    }

    /// Whether picking the launderer fails the scenario. Most alerts is only reported:
    /// alerts are meant to point at the launderer (DECISIONS.md, A5).
    pub fn gates(self) -> bool {
        self != Baseline::MostAlerts
    }
}

/// One baseline's scores on days 1 to `day`.
#[derive(Debug, Clone, PartialEq)]
pub struct Ranking {
    pub baseline: Baseline,
    pub day: Day,
    /// Every client's score, in `scenario.clients` order.
    pub scores: Vec<(ClientId, f64)>,
}

impl Ranking {
    /// Who the strategy would SAR: every client tied for the highest score, equal up to rounding
    /// ([`approx_eq`]). Empty when the highest score is 0: the strategy has nothing to go on.
    pub fn top(&self) -> Vec<&ClientId> {
        let best = self.scores.iter().map(|(_, s)| *s).fold(0.0, f64::max);
        if best == 0.0 {
            return Vec::new();
        }
        self.scores
            .iter()
            .filter(|(_, s)| approx_eq(*s, best))
            .map(|(c, _)| c)
            .collect()
    }
}

/// One baseline's ranking on days 1 to `day`.
pub fn rank(s: &Scenario, baseline: Baseline, day: Day) -> Ranking {
    let owners: HashMap<&AccountId, &ClientId> = s
        .accounts
        .iter()
        .filter_map(|a| match &a.holder {
            Holder::Client { client } => Some((&a.id, client)),
            Holder::External { .. } => None,
        })
        .collect();
    let scores = s
        .clients
        .iter()
        .map(|c| {
            let activity = Activity::new(s, &owners, &c.id, day);
            (c.id.clone(), activity.score(s, baseline))
        })
        .collect();
    Ranking {
        baseline,
        day,
        scores,
    }
}

/// Day 1 alone gives nothing to compare against, so no baseline reports on it.
const EARLIEST_REPORT: Day = 2;

/// Every baseline on every day it reports on, from the start of the laundering (or day 2, if that's
/// later) to *k* − 1 (PRD §6), by day, then in [`Baseline::ALL`] order.
pub fn rankings(s: &Scenario) -> Vec<Ranking> {
    let first = s.laundering_starts().unwrap_or(EARLIEST_REPORT);
    (first.max(EARLIEST_REPORT)..s.answer.cash_out_day)
        .flat_map(|day| Baseline::ALL.map(|b| rank(s, b, day)))
        .collect()
}

/// A client's transactions on days 1 to *d*: those with either side in one of its accounts,
/// each once (what its tab shows), and the counterparty of each that has one, with its amount.
struct Activity<'a> {
    client: &'a ClientId,
    day: Day,
    txns: Vec<&'a Txn>,
    /// The other account, when it isn't the client's own (another client's account counts),
    /// and the amount paid in cents.
    counterparties: Vec<(&'a AccountId, i64)>,
}

impl<'a> Activity<'a> {
    fn new(
        s: &'a Scenario,
        owners: &HashMap<&AccountId, &ClientId>,
        client: &'a ClientId,
        day: Day,
    ) -> Self {
        let mine = |a: &AccountId| owners.get(a) == Some(&client);
        let mut activity = Activity {
            client,
            day,
            txns: Vec::new(),
            counterparties: Vec::new(),
        };
        for t in s.transactions.iter().filter(|t| t.day <= day) {
            match (mine(&t.from), mine(&t.to)) {
                (true, true) => {}
                (true, false) => activity.counterparties.push((&t.to, cents(t))),
                (false, true) => activity.counterparties.push((&t.from, cents(t))),
                (false, false) => continue,
            }
            activity.txns.push(t);
        }
        activity
    }

    fn score(&self, s: &Scenario, baseline: Baseline) -> f64 {
        let home = s.case.home_currency;
        match baseline {
            Baseline::HighestVolume => self.usd(s, |_| true),
            Baseline::MostCash => self.usd(s, |t| t.format == PaymentFormat::Cash),
            Baseline::MostUniqueCounterparties => {
                count(times_seen(self.counterparties.iter().map(|(a, _)| a)).len())
            }
            Baseline::MostForeignCurrency => count(
                self.txns
                    .iter()
                    .filter(|t| t.currency_paid != home || t.currency_received != home)
                    .count(),
            ),
            Baseline::MostAlerts => alerts_opened(s, self.client, self.day),
            // The spike's `oneoff_txn`: transactions whose (counterparty, amount) never repeats.
            Baseline::MostOneOffCounterparties => count(
                times_seen(self.counterparties.iter())
                    .values()
                    .filter(|&&n| n == 1)
                    .count(),
            ),
        }
    }

    /// The USD value of the amount paid, over the transactions `keep` accepts.
    fn usd(&self, s: &Scenario, keep: impl Fn(&Txn) -> bool) -> f64 {
        self.txns
            .iter()
            .filter(|t| keep(t))
            .map(|t| t.amount_paid * s.usd_rates[&t.currency_paid])
            .sum()
    }
}

/// The alerts on `client` that opened on days 1 to `day`: those its tab lists on that day.
fn alerts_opened(s: &Scenario, client: &ClientId, day: Day) -> f64 {
    count(
        s.alerts
            .iter()
            .filter(|a| &a.client == client && a.updates.first().is_some_and(|u| u.day <= day))
            .count(),
    )
}

/// How many times each key occurs.
fn times_seen<K: Ord>(keys: impl Iterator<Item = K>) -> BTreeMap<K, usize> {
    let mut seen = BTreeMap::new();
    for k in keys {
        *seen.entry(k).or_default() += 1;
    }
    seen
}

/// The amount paid, rounded to the cent, as the spike compares amounts.
fn cents(t: &Txn) -> i64 {
    (t.amount_paid * 100.0).round() as i64
}

/// A count as a score.
fn count(n: usize) -> f64 {
    n as f64
}
