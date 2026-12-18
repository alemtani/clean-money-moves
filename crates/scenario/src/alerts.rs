//! The alert rulebook (PRD §3.8): fixed, versioned, deterministic threshold rules, computed at
//! build from the transactions a scenario ships, never from its labels.
//!
//! The extractor stores what [`compute`] returns in the scenario file, and lint recomputes it and
//! compares, so a stored alert can't be edited by hand.

use crate::model::{
    AccountId, Alert, AlertId, AlertRule, AlertUpdate, ClientId, Day, Holder, Measured, Minute,
    Scenario, Txn, TxnId,
};
use crate::money::approx_eq;

/// The rulebook version this code computes.
pub const RULEBOOK_VERSION: u32 = 1;

/// Rapid movement of funds: at the end of day *d*, money in and money out over days *d* − 1 and
/// *d*. It breaches when money in is at least [`MIN_MONEY_IN_USD`] and money out at least
/// [`MIN_SHARE_OUT`] of it.
pub mod rapid_movement {
    use crate::model::Day;

    /// The window, in days, ending on the day measured.
    pub const WINDOW_DAYS: Day = 2;
    /// The share of money in that goes out.
    pub const MIN_SHARE_OUT: f64 = 0.8;
    /// Money in over the window, in USD.
    pub const MIN_MONEY_IN_USD: f64 = 10_000.0;
}

/// The first day of a rule window of `days` days that ends on `day`, from day 1 at the earliest.
pub fn window_start(day: Day, days: Day) -> Day {
    day.saturating_sub(days - 1).max(1)
}

/// A rule: every alert it raises on one client, given every client's money in and out, with IDs
/// left blank for [`compute`] to number.
type Rule = fn(&ClientId, &[Movement]) -> Vec<Alert>;

/// The rulebook, in rule order ([`AlertRule`]'s order).
const RULES: &[Rule] = &[rapid_movement];

/// Every alert the current rulebook raises on `scenario`'s transactions, numbered in the order
/// they open: by day, then time, then client.
pub fn compute(scenario: &Scenario) -> Vec<Alert> {
    let movements = movements(scenario);
    let mut alerts: Vec<Alert> = RULES
        .iter()
        .flat_map(|rule| {
            let movements = &movements;
            scenario
                .clients
                .iter()
                .flat_map(move |client| rule(&client.id, movements))
        })
        .collect();
    alerts.sort_by(|a, b| opened(a).cmp(&opened(b)));
    for (n, alert) in (1..).zip(&mut alerts) {
        alert.id = AlertId::new(format!("al_{n}"));
    }
    alerts
}

/// When an alert opened, and its client, for numbering.
fn opened(alert: &Alert) -> (Day, Minute, &ClientId) {
    let first = &alert.updates[0];
    (first.day, first.minute, &alert.client)
}

/// Money moving in or out of one client: a transaction seen from that client's side.
struct Movement<'a> {
    client: &'a ClientId,
    txn: &'a Txn,
    /// Money in, or else money out.
    inbound: bool,
    in_usd: f64,
    out_usd: f64,
}

/// Every client's money in and out, in (day, minute, ID) order. A transaction between two
/// clients is money out for one and in for the other; one between a client's own accounts is
/// neither (DECISIONS.md, "Contract (M0)").
fn movements(scenario: &Scenario) -> Vec<Movement<'_>> {
    let owner = |account: &AccountId| {
        scenario.account(account).and_then(|a| match &a.holder {
            Holder::Client { client } => Some(client),
            Holder::External { .. } => None,
        })
    };
    let usd = |currency| {
        scenario
            .usd_rates
            .get(&currency)
            .copied()
            .unwrap_or(f64::NAN)
    };
    let mut txns: Vec<&Txn> = scenario.transactions.iter().collect();
    txns.sort_by(|a, b| (a.day, a.minute, &a.id).cmp(&(b.day, b.minute, &b.id)));
    let mut out = Vec::new();
    for txn in txns {
        let (from, to) = (owner(&txn.from), owner(&txn.to));
        if from == to {
            continue;
        }
        if let Some(client) = to {
            let in_usd = txn.amount_received * usd(txn.currency_received);
            out.push(Movement {
                client,
                txn,
                inbound: true,
                in_usd,
                out_usd: 0.0,
            });
        }
        if let Some(client) = from {
            let out_usd = txn.amount_paid * usd(txn.currency_paid);
            out.push(Movement {
                client,
                txn,
                inbound: false,
                in_usd: 0.0,
                out_usd,
            });
        }
    }
    out
}

/// `client`'s rapid movement alerts. Measured at the end of each day the client moved money:
/// money in over the window, and money out after the window's first money in. A breach the day
/// after an update adds the transactions the alert doesn't hold yet; any other breach opens a new
/// one. IDs are left blank for [`compute`] to number.
fn rapid_movement(client: &ClientId, movements: &[Movement]) -> Vec<Alert> {
    use rapid_movement::{MIN_MONEY_IN_USD, MIN_SHARE_OUT, WINDOW_DAYS};
    let mine: Vec<&Movement> = movements.iter().filter(|m| m.client == client).collect();
    let mut days: Vec<Day> = mine.iter().map(|m| m.txn.day).collect();
    days.dedup();
    let mut alerts: Vec<Alert> = Vec::new();
    for day in days {
        let from = window_start(day, WINDOW_DAYS);
        let window: Vec<&Movement> = mine
            .iter()
            .copied()
            .filter(|m| (from..=day).contains(&m.txn.day))
            .skip_while(|m| !m.inbound)
            .collect();
        let money_in: f64 = window.iter().map(|m| m.in_usd).sum();
        let money_out: f64 = window.iter().map(|m| m.out_usd).sum();
        if !(at_least(money_in, MIN_MONEY_IN_USD) && at_least(money_out, MIN_SHARE_OUT * money_in))
        {
            continue;
        }
        let ongoing = alerts
            .last_mut()
            .filter(|a| a.updates.last().is_some_and(|u| u.day + 1 == day));
        let known: Vec<TxnId> = ongoing
            .as_ref()
            .map(|a| a.updates.iter().flat_map(|u| u.txns.clone()).collect())
            .unwrap_or_default();
        let mut txns = evidence(&window, MIN_SHARE_OUT * money_in);
        txns.retain(|t| !known.contains(&t.id));
        let Some(latest) = txns.last() else {
            continue; // Nothing new: not an update.
        };
        let update = AlertUpdate {
            day,
            minute: latest.minute,
            txns: txns.iter().map(|t| t.id.clone()).collect(),
            measured: Measured::RapidMovement {
                money_in_usd: money_in,
                money_out_usd: money_out,
            },
        };
        match ongoing {
            Some(alert) => alert.updates.push(update),
            None => alerts.push(Alert {
                id: AlertId::new(""),
                client: client.clone(),
                rule: AlertRule::RapidMovement,
                updates: vec![update],
            }),
        }
    }
    alerts
}

/// What a breach shows, in time order: every payment in of the `window`, and its payments out,
/// from the first, until they reach `enough`.
fn evidence<'a>(window: &[&'a Movement], enough: f64) -> Vec<&'a Txn> {
    let mut out = 0.0;
    let mut txns = Vec::new();
    for m in window {
        if m.inbound {
            txns.push(m.txn);
        } else if !at_least(out, enough) {
            out += m.out_usd;
            txns.push(m.txn);
        }
    }
    txns
}

/// `value` ≥ `threshold`, where a value off only by rounding counts as equal.
fn at_least(value: f64, threshold: f64) -> bool {
    value >= threshold || approx_eq(value, threshold)
}
