//! Alerts in the view (DESIGN.md §6.5): each open client's alert as it stood at the end of the
//! view's day, built from the updates the scenario file holds.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use scenario::alerts::{
    above_expected_profile, change_from_previous, funnel, rapid_movement, round_amounts,
    similar_amounts, window_start,
};
use scenario::{
    AccountId, Alert, AlertId, AlertUpdate, ClientId, Currency, Day, Direction, Measured, Scenario,
    Txn, TxnId,
};

use crate::view::{AlertChange, AlertUpdateView, AlertView, FirstSeen, Rationale, TxnView};
use crate::visibility::usd_to_home;

/// The alerts of the `open` clients, with their updates through `day`, most recently updated
/// first. `counted` is [`scenario::alerts::counted`]'s, and `first_seen` the view's: the day each
/// client met each counterparty. Ties keep the scenario's order: rulebook order, then the order
/// they opened.
pub(crate) fn alert_views(
    scenario: &Scenario,
    counted: &HashMap<AlertId, BTreeMap<Day, Vec<TxnId>>>,
    day: Day,
    open: &[&ClientId],
    first_seen: &[FirstSeen],
) -> Vec<AlertView> {
    let mut views: Vec<AlertView> = scenario
        .alerts
        .iter()
        .filter(|alert| open.contains(&&alert.client))
        .filter_map(|alert| as_of(scenario, alert, counted.get(&alert.id)?, day, first_seen))
        .collect();
    views.sort_by_key(|view| view.rule);
    // Stable: equal times keep rulebook order, then opening order.
    views.sort_by_key(|view| std::cmp::Reverse(latest(view)));
    views
}

/// `alert` as it stood at the end of `day`; `None` before it opened. Every update on the day it
/// opened is its opening; an update on a later day is an update.
fn as_of(
    scenario: &Scenario,
    alert: &Alert,
    counted: &BTreeMap<Day, Vec<TxnId>>,
    day: Day,
    first_seen: &[FirstSeen],
) -> Option<AlertView> {
    let opened = alert.updates.first()?.day;
    let met: HashMap<&AccountId, Day> = first_seen
        .iter()
        .filter(|seen| seen.client == alert.client)
        .map(|seen| (&seen.counterparty, seen.day))
        .collect();
    let updates: Vec<AlertUpdateView> = alert
        .updates
        .iter()
        .take_while(|update| update.day <= day)
        .map(|update| AlertUpdateView {
            day: update.day,
            minute: update.minute,
            change: if update.day == opened {
                AlertChange::Opened
            } else {
                AlertChange::Updated
            },
            txns: update.txns.clone(),
            counted: counted.get(&update.day).cloned().unwrap_or_default(),
            singled_out: singled_out(scenario, update, &met),
            rationale: rationale(scenario, update, &met),
        })
        .collect();
    (!updates.is_empty()).then(|| AlertView {
        id: alert.id.clone(),
        client: alert.client.clone(),
        rule: alert.rule,
        updates,
    })
}

/// When an alert was last updated. Every view has an update.
fn latest(view: &AlertView) -> (Day, u16) {
    view.updates.last().map_or((0, 0), |u| (u.day, u.minute))
}

/// The update's transactions its rule is about: a funnel's with a new counterparty, all of them for
/// similar or round amounts and foreign activity, which hold only payments of that kind. The other
/// rules measure the client's whole day, so single out none.
fn singled_out(
    scenario: &Scenario,
    update: &AlertUpdate,
    met: &HashMap<&AccountId, Day>,
) -> Vec<TxnId> {
    let is_new = |account| {
        met.get(account)
            .is_some_and(|&first| funnel::is_new(first, update.day))
    };
    match update.measured {
        Measured::FunnelIn { .. } | Measured::FunnelOut { .. } => transactions(scenario, update)
            .filter(|txn| is_new(&txn.from) || is_new(&txn.to))
            .map(|txn| txn.id.clone())
            .collect(),
        Measured::SimilarAmounts { .. }
        | Measured::RoundAmounts { .. }
        | Measured::ForeignActivity { .. } => update.txns.clone(),
        Measured::RapidMovement { .. }
        | Measured::AboveExpectedProfile { .. }
        | Measured::ChangeFromPrevious { .. } => vec![],
    }
}

/// The transactions an update adds, in time order.
fn transactions<'a>(
    scenario: &'a Scenario,
    update: &'a AlertUpdate,
) -> impl Iterator<Item = &'a Txn> {
    scenario
        .transactions
        .iter()
        .filter(|txn| update.txns.contains(&txn.id))
}

/// The measured numbers against the rule's thresholds, over the rule's window. Rules measure in
/// USD; the player reads what they measured, and their thresholds, in the home currency.
/// `met` is the day the alert's client first dealt with each counterparty.
fn rationale(
    scenario: &Scenario,
    update: &AlertUpdate,
    met: &HashMap<&AccountId, Day>,
) -> Rationale {
    let day = update.day;
    let home: &dyn Fn(f64) -> f64 = &|usd| usd_to_home(scenario, usd);
    let new_today = || first_seen_that_day(scenario, update, met);
    match update.measured {
        Measured::RapidMovement {
            money_in_usd,
            money_out_usd,
        } => Rationale::RapidMovement {
            window_from: window_start(day, rapid_movement::WINDOW_DAYS),
            window_to: day,
            money_in_home: home(money_in_usd),
            money_out_home: home(money_out_usd),
            share_out: money_out_usd / money_in_usd,
            min_share_out: rapid_movement::MIN_SHARE_OUT,
            min_money_in_home: home(rapid_movement::MIN_MONEY_IN_USD),
        },
        Measured::FunnelIn {
            senders,
            new_senders,
        } => funnel_rationale(day, Direction::In, senders, new_senders, new_today()),
        Measured::FunnelOut {
            recipients,
            new_recipients,
        } => funnel_rationale(day, Direction::Out, recipients, new_recipients, new_today()),
        Measured::AboveExpectedProfile {
            money_in_usd,
            expected_in_usd,
            money_out_usd,
            expected_out_usd,
        } => profile_rationale(
            day,
            home,
            [money_in_usd, expected_in_usd],
            [money_out_usd, expected_out_usd],
        ),
        Measured::ChangeFromPrevious {
            volume_usd,
            previous_average_usd,
        } => change_rationale(day, home, volume_usd, previous_average_usd),
        Measured::SimilarAmounts {
            direction,
            count,
            total_usd,
            lowest_usd,
            highest_usd,
        } => similar_rationale(
            day,
            home,
            direction,
            count,
            [total_usd, lowest_usd, highest_usd],
        ),
        Measured::RoundAmounts { count } => Rationale::RoundAmounts {
            window_from: window_start(day, round_amounts::WINDOW_DAYS),
            window_to: day,
            count,
            min_count: round_amounts::MIN_COUNT,
            unit: round_amounts::UNIT,
        },
        Measured::ForeignActivity {
            foreign_usd,
            previous_average_usd,
        } => Rationale::ForeignActivity {
            window_from: day,
            window_to: day,
            foreign_home: home(foreign_usd),
            currencies: foreign_currencies(scenario, update),
            previous_average_home: home(previous_average_usd),
            min_multiple: change_from_previous::MIN_MULTIPLE,
            min_foreign_home: home(change_from_previous::MIN_VOLUME_USD),
        },
    }
}

/// Funnel in or out on `day`: distinct counterparties that way over the window, those of them new
/// in it, and those of them new on `day`.
fn funnel_rationale(
    day: Day,
    direction: Direction,
    parties: u32,
    new: u32,
    new_today: u32,
) -> Rationale {
    let (window_from, min_parties, min_new) = (
        window_start(day, funnel::WINDOW_DAYS),
        funnel::MIN_COUNTERPARTIES,
        funnel::MIN_NEW,
    );
    match direction {
        Direction::In => Rationale::FunnelIn {
            window_from,
            window_to: day,
            senders: parties,
            new_senders: new,
            new_today,
            min_senders: min_parties,
            min_new,
        },
        Direction::Out => Rationale::FunnelOut {
            window_from,
            window_to: day,
            recipients: parties,
            new_recipients: new,
            new_today,
            min_recipients: min_parties,
            min_new,
        },
    }
}

/// How many of the counterparties in the update's transactions its client first dealt with on the
/// update's day. All of them are in it: it adds every payment of its day that its rule counts.
fn first_seen_that_day(
    scenario: &Scenario,
    update: &AlertUpdate,
    met: &HashMap<&AccountId, Day>,
) -> u32 {
    let first_seen: BTreeSet<&AccountId> = transactions(scenario, update)
        .flat_map(|txn| [&txn.from, &txn.to])
        .filter(|account| met.get(account) == Some(&update.day))
        .collect();
    first_seen.len() as u32
}

/// Change from previous activity on `day`.
fn change_rationale(
    day: Day,
    home: &dyn Fn(f64) -> f64,
    volume_usd: f64,
    previous_average_usd: f64,
) -> Rationale {
    Rationale::ChangeFromPrevious {
        window_from: day,
        window_to: day,
        volume_home: home(volume_usd),
        previous_average_home: home(previous_average_usd),
        min_multiple: change_from_previous::MIN_MULTIPLE,
        min_volume_home: home(change_from_previous::MIN_VOLUME_USD),
    }
}

/// The currencies other than the home one in the update's transactions, each once, by code.
fn foreign_currencies(scenario: &Scenario, update: &AlertUpdate) -> Vec<Currency> {
    let currencies: BTreeSet<Currency> = transactions(scenario, update)
        .flat_map(|txn| [txn.currency_paid, txn.currency_received])
        .filter(|currency| *currency != scenario.case.home_currency)
        .collect();
    currencies.into_iter().collect()
}

/// Same or similar amounts on `day`: `count` payments that way, with their total, lowest and
/// highest amounts.
fn similar_rationale(
    day: Day,
    home: &dyn Fn(f64) -> f64,
    direction: Direction,
    count: u32,
    usd: [f64; 3],
) -> Rationale {
    let [total_home, lowest_home, highest_home] = usd.map(home);
    Rationale::SimilarAmounts {
        window_from: window_start(day, similar_amounts::WINDOW_DAYS),
        window_to: day,
        direction,
        count,
        total_home,
        lowest_home,
        highest_home,
        min_count: similar_amounts::MIN_COUNT,
        max_spread: similar_amounts::MAX_SPREAD,
        min_total_home: home(similar_amounts::MIN_TOTAL_USD),
    }
}

/// Activity above expected profile on `day`: money in and out, each as (measured, expected)
/// in USD.
fn profile_rationale(
    day: Day,
    home: &dyn Fn(f64) -> f64,
    money_in: [f64; 2],
    money_out: [f64; 2],
) -> Rationale {
    let ([money_in_usd, expected_in_usd], [money_out_usd, expected_out_usd]) =
        (money_in, money_out);
    Rationale::AboveExpectedProfile {
        window_from: day,
        window_to: day,
        money_in_home: home(money_in_usd),
        expected_in_home: home(expected_in_usd),
        in_over: above_expected_profile::over(money_in_usd, expected_in_usd),
        money_out_home: home(money_out_usd),
        expected_out_home: home(expected_out_usd),
        out_over: above_expected_profile::over(money_out_usd, expected_out_usd),
        max_share: above_expected_profile::MAX_SHARE,
    }
}

/// Puts on each transaction the IDs of the alerts in `alerts` that hold it.
pub(crate) fn tag_transactions(transactions: &mut [TxnView], alerts: &[AlertView]) {
    let mut holding: HashMap<&TxnId, Vec<AlertId>> = HashMap::new();
    for alert in alerts {
        for txn in alert.updates.iter().flat_map(|u| &u.txns) {
            holding.entry(txn).or_default().push(alert.id.clone());
        }
    }
    for txn in transactions {
        if let Some(ids) = holding.get(&txn.id) {
            txn.alerts = ids.clone();
        }
    }
}
