//! The alert rulebook (PRD §3.8): fixed, versioned, deterministic threshold rules, computed at
//! build from the transactions a scenario ships, never from its labels.
//!
//! The extractor stores what [`compute`] returns in the scenario file, and lint recomputes it and
//! compares, so a stored alert can't be edited by hand.
//!
//! Every rule is measured at the end of each day. An alert stays open while its rule breaches day
//! after day: a breach that counts a transaction of its own day updates the open alert, or opens
//! one if none is, and any other breach adds nothing. An alert holds every transaction its totals
//! have counted (DECISIONS.md, "Senior analyst game").

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::RangeInclusive;

use crate::model::{
    AccountId, Alert, AlertId, AlertRule, AlertUpdate, Client, ClientId, Currency, Day, Direction,
    Holder, Measured, Minute, Scenario, Txn, TxnId,
};
use crate::money::approx_eq;

/// The rulebook version this code computes for new scenario files.
pub const RULEBOOK_VERSION: u32 = 2;

/// The rules of each rulebook version this code can compute, in rule order. Rulebook 1 is rapid
/// movement alone; rulebook 2 adds the other seven.
pub fn rulebook(version: u32) -> Option<&'static [AlertRule]> {
    match version {
        1 => Some(&[AlertRule::RapidMovement]),
        2 => Some(&[
            AlertRule::RapidMovement,
            AlertRule::FunnelIn,
            AlertRule::FunnelOut,
            AlertRule::AboveExpectedProfile,
            AlertRule::ChangeFromPrevious,
            AlertRule::SimilarAmounts,
            AlertRule::RoundAmounts,
            AlertRule::ForeignActivity,
        ]),
        _ => None,
    }
}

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

/// Funnel in and funnel out: distinct senders (or recipients) over the window, some of them new.
/// A counterparty is new when its first payment with the client, either way, falls inside the
/// window and after [`HISTORY_DAYS`].
pub mod funnel {
    use crate::model::Day;

    pub const WINDOW_DAYS: Day = 3;
    pub const MIN_COUNTERPARTIES: u32 = 5;
    pub const MIN_NEW: u32 = 3;
    /// Day 1 is history: every counterparty first appears then, so none is new.
    pub const HISTORY_DAYS: Day = 1;

    /// Whether a counterparty first seen on `first_seen` is new to the window that ends on `day`.
    pub fn is_new(first_seen: Day, day: Day) -> bool {
        first_seen >= super::window_start(day, WINDOW_DAYS) && first_seen > HISTORY_DAYS
    }
}

/// Activity above expected profile: a day's money in, or money out, above a share of the KYC
/// card's expected daily amount.
pub mod above_expected_profile {
    /// Breaches when the day's amount is more than this share of the expected one.
    pub const MAX_SHARE: f64 = 1.5;

    /// Whether a day's `amount` is over the profile, against the `expected` daily amount.
    pub fn over(amount: f64, expected: f64) -> bool {
        super::more_than(amount, MAX_SHARE * expected)
    }
}

/// Change from previous activity, and foreign activity: a day's volume against the daily
/// average of every day before it.
pub mod change_from_previous {
    /// Breaches when the day's volume is at least this multiple of the previous average.
    pub const MIN_MULTIPLE: f64 = 3.0;
    /// And at least this much, in USD.
    pub const MIN_VOLUME_USD: f64 = 10_000.0;
}

/// Same or similar amounts: payments one way within a few percent of each other.
pub mod similar_amounts {
    use crate::model::Day;

    pub const WINDOW_DAYS: Day = 3;
    pub const MIN_COUNT: u32 = 3;
    /// The highest payment is at most this much more than the lowest.
    pub const MAX_SPREAD: f64 = 0.05;
    pub const MIN_TOTAL_USD: f64 = 10_000.0;
}

/// Round amounts: payments in exact multiples of [`UNIT`] in the currency the client's account
/// sees them in.
pub mod round_amounts {
    use crate::model::Day;

    pub const WINDOW_DAYS: Day = 3;
    pub const MIN_COUNT: u32 = 3;
    pub const UNIT: f64 = 1_000.0;
}

/// The first day of a rule window of `days` days that ends on `day`, from day 1 at the earliest.
pub fn window_start(day: Day, days: Day) -> Day {
    day.saturating_sub(days - 1).max(1)
}

/// Every alert the current rulebook raises on `scenario`'s transactions, numbered in the order
/// they open: by day, then time, then client.
pub fn compute(scenario: &Scenario) -> Vec<Alert> {
    compute_rules(scenario, rulebook(RULEBOOK_VERSION).unwrap_or_default())
}

/// Every alert `rules` raise on `scenario`'s transactions, numbered as in [`compute`]. Ties
/// keep rule order.
pub fn compute_rules(scenario: &Scenario, rules: &[AlertRule]) -> Vec<Alert> {
    let movements = movements(scenario);
    let mut alerts: Vec<Alert> = rules
        .iter()
        .flat_map(|&rule| {
            let movements = &movements;
            scenario.clients.iter().flat_map(move |client| {
                let mine: Vec<&Movement> = movements
                    .iter()
                    .filter(|m| m.client == &client.id)
                    .collect();
                raise(scenario, client, rule, &mine)
            })
        })
        .collect();
    alerts.sort_by(|a, b| opened(a).cmp(&opened(b)));
    for (n, alert) in (1..).zip(&mut alerts) {
        alert.id = AlertId::new(format!("al_{n}"));
    }
    alerts
}

/// The transactions each update of the scenario's alerts counted, in time order, by alert and day.
/// An update stores only the ones it adds. The ones it counted include earlier ones still in the
/// rule's window, but not every earlier one: a similar amounts alert moves on to a larger group.
pub fn counted(scenario: &Scenario) -> HashMap<AlertId, BTreeMap<Day, Vec<TxnId>>> {
    let movements = movements(scenario);
    let by_alert = scenario.alerts.iter().map(|alert| {
        let breaches = breaches_behind(scenario, &movements, alert);
        let by_day = alert.updates.iter().filter_map(|update| {
            let breach = breaches.iter().find(|b| b.day == update.day)?;
            let txns = breach.txns.iter().map(|t| t.id.clone()).collect();
            Some((update.day, txns))
        });
        (alert.id.clone(), by_day.collect())
    });
    by_alert.collect()
}

/// The days each of the scenario's alerts is open: from its first update for as long as its rule
/// breaches day after day. That can outlast its last update, because a breach with no transaction
/// of its own day adds nothing to the alert but keeps it open (PRD §3.8).
pub fn open_days(scenario: &Scenario) -> HashMap<AlertId, RangeInclusive<Day>> {
    let movements = movements(scenario);
    let by_alert = scenario.alerts.iter().filter_map(|alert| {
        let first = alert.updates.first()?.day;
        let last = breaches_behind(scenario, &movements, alert)
            .iter()
            .map(|breach| breach.day)
            .filter(|&day| day > first)
            .zip(first + 1..)
            .take_while(|(day, next)| day == next)
            .last()
            .map_or(first, |(day, _)| day);
        Some((alert.id.clone(), first..=last))
    });
    by_alert.collect()
}

/// The stream of breaches that `alert`'s updates come from, in day order. Money in and money out
/// breach apart, even on the same day, and share no transaction, so one of the first update's
/// tells which stream it is. Empty for an alert the rule doesn't raise.
fn breaches_behind<'a>(
    scenario: &Scenario,
    movements: &[Movement<'a>],
    alert: &Alert,
) -> Vec<Breach<'a>> {
    let (Some(client), Some(first)) = (scenario.client(&alert.client), alert.updates.first())
    else {
        return Vec::new();
    };
    let mine: Vec<&Movement> = movements
        .iter()
        .filter(|m| m.client == &alert.client)
        .collect();
    streams(scenario, client, alert.rule, &mine)
        .into_iter()
        .find(|breaches| {
            let mut txns = breaches.iter().flat_map(|b| &b.txns);
            txns.any(|t| first.txns.contains(&t.id))
        })
        .unwrap_or_default()
}

/// One rule's alerts on one client, given its money in and out in time order.
fn raise(scenario: &Scenario, client: &Client, rule: AlertRule, mine: &[&Movement]) -> Vec<Alert> {
    streams(scenario, client, rule, mine)
        .into_iter()
        .flat_map(|breaches| alerts_from(&client.id, rule, breaches))
        .collect()
}

/// One rule's breaches on one client, in day order, in a stream for each alert that can be open at
/// once: similar amounts measures money in and money out apart.
fn streams<'a>(
    scenario: &Scenario,
    client: &Client,
    rule: AlertRule,
    mine: &[&Movement<'a>],
) -> Vec<Vec<Breach<'a>>> {
    let last_day = scenario.transactions.iter().map(|t| t.day).max();
    let days: Vec<Day> = (1..=last_day.unwrap_or(0)).collect();
    match rule {
        AlertRule::RapidMovement => vec![rapid_movement(mine, &days)],
        AlertRule::FunnelIn => vec![funnel(mine, &days, Direction::In)],
        AlertRule::FunnelOut => vec![funnel(mine, &days, Direction::Out)],
        AlertRule::AboveExpectedProfile => vec![above_expected_profile(scenario, client, mine)],
        AlertRule::ChangeFromPrevious => vec![change_from_previous(mine, &days, rule)],
        AlertRule::SimilarAmounts => vec![
            similar_amounts(mine, &days, Direction::In),
            similar_amounts(mine, &days, Direction::Out),
        ],
        AlertRule::RoundAmounts => vec![round_amounts(mine, &days)],
        AlertRule::ForeignActivity => vec![change_from_previous(mine, &days, rule)],
    }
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
    direction: Direction,
    /// The other side's account: an outside account or another client's.
    counterparty: &'a AccountId,
    /// What the client's account sees: the amount received for money in, paid for money out.
    amount: f64,
    /// `amount` in USD.
    usd: f64,
    /// Either side is in a currency other than the case's home currency.
    foreign: bool,
}

impl Movement<'_> {
    fn is(&self, direction: Direction) -> bool {
        self.direction == direction
    }

    fn usd_if(&self, direction: Direction) -> f64 {
        if self.is(direction) { self.usd } else { 0.0 }
    }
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
    let usd = |currency: Currency| {
        scenario
            .usd_rates
            .get(&currency)
            .copied()
            .unwrap_or(f64::NAN)
    };
    let home = scenario.case.home_currency;
    let mut txns: Vec<&Txn> = scenario.transactions.iter().collect();
    txns.sort_by(|a, b| (a.day, a.minute, &a.id).cmp(&(b.day, b.minute, &b.id)));
    let mut out = Vec::new();
    for txn in txns {
        let (from, to) = (owner(&txn.from), owner(&txn.to));
        if from == to {
            continue;
        }
        let foreign = txn.currency_paid != home || txn.currency_received != home;
        if let Some(client) = to {
            out.push(Movement {
                client,
                txn,
                direction: Direction::In,
                counterparty: &txn.from,
                amount: txn.amount_received,
                usd: txn.amount_received * usd(txn.currency_received),
                foreign,
            });
        }
        if let Some(client) = from {
            out.push(Movement {
                client,
                txn,
                direction: Direction::Out,
                counterparty: &txn.to,
                amount: txn.amount_paid,
                usd: txn.amount_paid * usd(txn.currency_paid),
                foreign,
            });
        }
    }
    out
}

/// The days the client moved money, in order.
fn days_moved(mine: &[&Movement]) -> Vec<Day> {
    let mut days: Vec<Day> = mine.iter().map(|m| m.txn.day).collect();
    days.dedup();
    days
}

/// The movements on days `from` to `to`.
fn between<'a, 'm>(mine: &[&'a Movement<'m>], from: Day, to: Day) -> Vec<&'a Movement<'m>> {
    mine.iter()
        .copied()
        .filter(|m| (from..=to).contains(&m.txn.day))
        .collect()
}

/// A rule's breach at the end of `day`: the transactions its totals count, in time order.
struct Breach<'a> {
    day: Day,
    txns: Vec<&'a Txn>,
    measured: Measured,
}

impl<'a> Breach<'a> {
    fn new(day: Day, movements: &[&Movement<'a>], measured: Measured) -> Self {
        Breach {
            day,
            txns: movements.iter().map(|m| m.txn).collect(),
            measured,
        }
    }
}

/// The alerts one stream of breaches, in day order, opens and grows. IDs are left blank for
/// [`compute_rules`] to number.
fn alerts_from(client: &ClientId, rule: AlertRule, breaches: Vec<Breach>) -> Vec<Alert> {
    let mut alerts: Vec<Alert> = Vec::new();
    let mut last_breach: Day = 0;
    let mut open = false;
    for breach in breaches {
        open &= last_breach + 1 == breach.day;
        last_breach = breach.day;
        // The window still holds enough, but nothing happened on the day itself.
        if !breach.txns.iter().any(|t| t.day == breach.day) {
            continue;
        }
        let ongoing = alerts.last_mut().filter(|_| open);
        open = true;
        let known: Vec<&TxnId> = ongoing
            .iter()
            .flat_map(|a| a.updates.iter().flat_map(|u| &u.txns))
            .collect();
        let txns: Vec<&Txn> = breach
            .txns
            .into_iter()
            .filter(|t| !known.contains(&&t.id))
            .collect();
        let update = AlertUpdate {
            day: breach.day,
            minute: txns.last().map_or(0, |t| t.minute),
            txns: txns.iter().map(|t| t.id.clone()).collect(),
            measured: breach.measured,
        };
        match ongoing {
            Some(alert) => alert.updates.push(update),
            None => alerts.push(Alert {
                id: AlertId::new(""),
                client: client.clone(),
                rule,
                updates: vec![update],
            }),
        }
    }
    alerts
}

/// Rapid movement: money in over the window, and money out after the window's first money in.
fn rapid_movement<'a>(mine: &[&Movement<'a>], days: &[Day]) -> Vec<Breach<'a>> {
    use rapid_movement::{MIN_MONEY_IN_USD, MIN_SHARE_OUT, WINDOW_DAYS};
    let mut breaches = Vec::new();
    for &day in days {
        let window: Vec<&Movement> = between(mine, window_start(day, WINDOW_DAYS), day)
            .into_iter()
            .skip_while(|m| !m.is(Direction::In))
            .collect();
        let money_in = total(window.iter().map(|m| m.usd_if(Direction::In)));
        let money_out = total(window.iter().map(|m| m.usd_if(Direction::Out)));
        if at_least(money_in, MIN_MONEY_IN_USD) && at_least(money_out, MIN_SHARE_OUT * money_in) {
            let measured = Measured::RapidMovement {
                money_in_usd: money_in,
                money_out_usd: money_out,
            };
            breaches.push(Breach::new(day, &window, measured));
        }
    }
    breaches
}

/// Funnel in or out: distinct counterparties paying in (or paid out) over the window, and how
/// many of them are new. The alert holds the window's payments that way.
fn funnel<'a>(mine: &[&Movement<'a>], days: &[Day], direction: Direction) -> Vec<Breach<'a>> {
    use funnel::{MIN_COUNTERPARTIES, MIN_NEW, WINDOW_DAYS, is_new};
    let mut first_seen: HashMap<&AccountId, Day> = HashMap::new();
    for m in mine {
        first_seen.entry(m.counterparty).or_insert(m.txn.day);
    }
    let mut breaches = Vec::new();
    for &day in days {
        let window: Vec<&Movement> = between(mine, window_start(day, WINDOW_DAYS), day)
            .into_iter()
            .filter(|m| m.is(direction))
            .collect();
        let parties: BTreeSet<&AccountId> = window.iter().map(|m| m.counterparty).collect();
        let new = parties
            .iter()
            .filter(|p| is_new(first_seen[*p], day))
            .count();
        let (parties, new) = (parties.len() as u32, new as u32);
        if parties >= MIN_COUNTERPARTIES && new >= MIN_NEW {
            let measured = match direction {
                Direction::In => Measured::FunnelIn {
                    senders: parties,
                    new_senders: new,
                },
                Direction::Out => Measured::FunnelOut {
                    recipients: parties,
                    new_recipients: new,
                },
            };
            breaches.push(Breach::new(day, &window, measured));
        }
    }
    breaches
}

/// Activity above expected profile: each day's money in against the card's expected daily
/// money in, and money out against money out. The alert holds the day's payments each way that
/// breached.
fn above_expected_profile<'a>(
    scenario: &Scenario,
    client: &Client,
    mine: &[&Movement<'a>],
) -> Vec<Breach<'a>> {
    use above_expected_profile::over;
    let home = scenario
        .usd_rates
        .get(&scenario.case.home_currency)
        .copied()
        .unwrap_or(f64::NAN);
    let expected_in = client.expected.daily_in * home;
    let expected_out = client.expected.daily_out * home;
    let mut breaches = Vec::new();
    for day in days_moved(mine) {
        let today = between(mine, day, day);
        let money_in = total(today.iter().map(|m| m.usd_if(Direction::In)));
        let money_out = total(today.iter().map(|m| m.usd_if(Direction::Out)));
        let breached_in = over(money_in, expected_in);
        let breached_out = over(money_out, expected_out);
        let counted: Vec<&Movement> = today
            .into_iter()
            .filter(|m| match m.direction {
                Direction::In => breached_in,
                Direction::Out => breached_out,
            })
            .collect();
        if !counted.is_empty() {
            let measured = Measured::AboveExpectedProfile {
                money_in_usd: money_in,
                expected_in_usd: expected_in,
                money_out_usd: money_out,
                expected_out_usd: expected_out,
            };
            breaches.push(Breach::new(day, &counted, measured));
        }
    }
    breaches
}

/// Change from previous activity, and foreign activity (`rule`): the day's volume, of every
/// movement or of foreign ones, against its daily average over every day before it, from day 2.
/// The alert holds the day's movements counted.
fn change_from_previous<'a>(
    mine: &[&Movement<'a>],
    days: &[Day],
    rule: AlertRule,
) -> Vec<Breach<'a>> {
    use change_from_previous::{MIN_MULTIPLE, MIN_VOLUME_USD};
    let foreign_only = rule == AlertRule::ForeignActivity;
    let kept: Vec<&Movement> = mine
        .iter()
        .copied()
        .filter(|m| m.foreign || !foreign_only)
        .collect();
    let mut breaches = Vec::new();
    for &day in days.iter().filter(|&&d| d >= 2) {
        let today = between(&kept, day, day);
        let volume = total(today.iter().map(|m| m.usd));
        let before = total(between(&kept, 1, day - 1).iter().map(|m| m.usd));
        let average = before / f64::from(day - 1);
        if at_least(volume, MIN_VOLUME_USD) && at_least(volume, MIN_MULTIPLE * average) {
            let measured = if foreign_only {
                Measured::ForeignActivity {
                    foreign_usd: volume,
                    previous_average_usd: average,
                }
            } else {
                Measured::ChangeFromPrevious {
                    volume_usd: volume,
                    previous_average_usd: average,
                }
            };
            breaches.push(Breach::new(day, &today, measured));
        }
    }
    breaches
}

/// Same or similar amounts, one way: the largest group of payments over the window whose
/// highest is within [`similar_amounts::MAX_SPREAD`] of its lowest, with enough of them and a
/// large enough total. The most payments win, then the larger total, then the lower amounts.
fn similar_amounts<'a>(
    mine: &[&Movement<'a>],
    days: &[Day],
    direction: Direction,
) -> Vec<Breach<'a>> {
    use similar_amounts::{MAX_SPREAD, MIN_COUNT, MIN_TOTAL_USD, WINDOW_DAYS};
    let mut breaches = Vec::new();
    for &day in days {
        let mut window: Vec<&Movement> = between(mine, window_start(day, WINDOW_DAYS), day)
            .into_iter()
            .filter(|m| m.is(direction))
            .collect();
        window.sort_by(|a, b| a.usd.total_cmp(&b.usd));
        let mut best: Option<(Vec<&Movement>, f64)> = None;
        for (i, low) in window.iter().enumerate() {
            let group: Vec<&Movement> = window[i..]
                .iter()
                .copied()
                .take_while(|m| at_most(m.usd, (1.0 + MAX_SPREAD) * low.usd))
                .collect();
            let sum = total(group.iter().map(|m| m.usd));
            let better = best.as_ref().is_none_or(|(b, t)| {
                (group.len(), sum).partial_cmp(&(b.len(), *t)) == Some(Ordering::Greater)
            });
            if group.len() as u32 >= MIN_COUNT && at_least(sum, MIN_TOTAL_USD) && better {
                best = Some((group, sum));
            }
        }
        if let Some((mut group, total)) = best {
            let (lowest, highest) = (group[0].usd, group[group.len() - 1].usd);
            group.sort_by(|a, b| in_time_order(a, b));
            let measured = Measured::SimilarAmounts {
                direction,
                count: group.len() as u32,
                total_usd: total,
                lowest_usd: lowest,
                highest_usd: highest,
            };
            breaches.push(Breach::new(day, &group, measured));
        }
    }
    breaches
}

/// Round amounts: payments either way over the window in exact multiples of
/// [`round_amounts::UNIT`], as the client's account sees them.
fn round_amounts<'a>(mine: &[&Movement<'a>], days: &[Day]) -> Vec<Breach<'a>> {
    use round_amounts::{MIN_COUNT, UNIT, WINDOW_DAYS};
    let round = |m: &&Movement| {
        let units = (m.amount / UNIT).round();
        units >= 1.0 && approx_eq(units * UNIT, m.amount)
    };
    let mut breaches = Vec::new();
    for &day in days {
        let found: Vec<&Movement> = between(mine, window_start(day, WINDOW_DAYS), day)
            .into_iter()
            .filter(round)
            .collect();
        if found.len() as u32 >= MIN_COUNT {
            let measured = Measured::RoundAmounts {
                count: found.len() as u32,
            };
            breaches.push(Breach::new(day, &found, measured));
        }
    }
    breaches
}

/// The sum of `amounts`, 0 when there are none.
fn total(amounts: impl Iterator<Item = f64>) -> f64 {
    amounts.fold(0.0, |sum, amount| sum + amount)
}

fn in_time_order(a: &Movement, b: &Movement) -> std::cmp::Ordering {
    (a.txn.day, a.txn.minute, &a.txn.id).cmp(&(b.txn.day, b.txn.minute, &b.txn.id))
}

/// `value` ≥ `threshold`, where a value off only by rounding counts as equal.
fn at_least(value: f64, threshold: f64) -> bool {
    value >= threshold || approx_eq(value, threshold)
}

/// `value` ≤ `threshold`, where a value off only by rounding counts as equal.
fn at_most(value: f64, threshold: f64) -> bool {
    value <= threshold || approx_eq(value, threshold)
}

/// `value` > `threshold`, where a value off only by rounding counts as equal, so not more.
fn more_than(value: f64, threshold: f64) -> bool {
    !at_most(value, threshold)
}
