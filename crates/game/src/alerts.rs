//! Alerts in the view (DESIGN.md §6.5): each open client's alert as it stood at the end of the
//! view's day, built from the updates the scenario file holds.

use std::collections::HashMap;

use scenario::alerts::{
    above_expected_profile, change_from_previous, funnel, rapid_movement, round_amounts,
    similar_amounts, window_start,
};
use scenario::{Alert, AlertId, AlertUpdate, ClientId, Day, Direction, Measured, Scenario, TxnId};

use crate::view::{AlertChange, AlertUpdateView, AlertView, Rationale, TxnView};

/// The alerts of the `open` clients, with their updates through `day`, most recently updated
/// first. Ties keep the scenario's order: rulebook order, then the order they opened.
pub(crate) fn alert_views(scenario: &Scenario, day: Day, open: &[&ClientId]) -> Vec<AlertView> {
    let mut views: Vec<AlertView> = scenario
        .alerts
        .iter()
        .filter(|alert| open.contains(&&alert.client))
        .filter_map(|alert| as_of(alert, day))
        .collect();
    views.sort_by_key(|view| view.rule);
    // Stable: equal times keep rulebook order, then opening order.
    views.sort_by_key(|view| std::cmp::Reverse(latest(view)));
    views
}

/// `alert` as it stood at the end of `day`; `None` before it opened. Every update on the day it
/// opened is its opening; an update on a later day is an update.
fn as_of(alert: &Alert, day: Day) -> Option<AlertView> {
    let opened = alert.updates.first()?.day;
    let updates: Vec<AlertUpdateView> = alert
        .updates
        .iter()
        .take_while(|update| update.day <= day)
        .map(|update| update_view(update, update.day == opened))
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

fn update_view(update: &AlertUpdate, first: bool) -> AlertUpdateView {
    AlertUpdateView {
        day: update.day,
        minute: update.minute,
        change: if first {
            AlertChange::Opened
        } else {
            AlertChange::Updated
        },
        txns: update.txns.clone(),
        rationale: rationale(update),
    }
}

/// The measured numbers against the rule's thresholds, over the rule's window.
fn rationale(update: &AlertUpdate) -> Rationale {
    let day = update.day;
    match update.measured {
        Measured::RapidMovement {
            money_in_usd,
            money_out_usd,
        } => Rationale::RapidMovement {
            window_from: window_start(day, rapid_movement::WINDOW_DAYS),
            window_to: day,
            money_in_usd,
            money_out_usd,
            share_out: money_out_usd / money_in_usd,
            min_share_out: rapid_movement::MIN_SHARE_OUT,
            min_money_in_usd: rapid_movement::MIN_MONEY_IN_USD,
        },
        Measured::FunnelIn {
            senders,
            new_senders,
        } => funnel_rationale(day, Direction::In, senders, new_senders),
        Measured::FunnelOut {
            recipients,
            new_recipients,
        } => funnel_rationale(day, Direction::Out, recipients, new_recipients),
        Measured::AboveExpectedProfile {
            money_in_usd,
            expected_in_usd,
            money_out_usd,
            expected_out_usd,
        } => profile_rationale(
            day,
            [money_in_usd, expected_in_usd],
            [money_out_usd, expected_out_usd],
        ),
        Measured::ChangeFromPrevious {
            volume_usd,
            previous_average_usd,
        } => change_rationale(day, false, volume_usd, previous_average_usd),
        Measured::SimilarAmounts {
            direction,
            count,
            total_usd,
            lowest_usd,
            highest_usd,
        } => similar_rationale(day, direction, count, [total_usd, lowest_usd, highest_usd]),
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
        } => change_rationale(day, true, foreign_usd, previous_average_usd),
    }
}

/// Funnel in or out on `day`: distinct counterparties that way over the window, and new ones.
fn funnel_rationale(day: Day, direction: Direction, parties: u32, new: u32) -> Rationale {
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
            min_senders: min_parties,
            min_new,
        },
        Direction::Out => Rationale::FunnelOut {
            window_from,
            window_to: day,
            recipients: parties,
            new_recipients: new,
            min_recipients: min_parties,
            min_new,
        },
    }
}

/// Change from previous activity, or foreign activity, on `day`.
fn change_rationale(day: Day, foreign: bool, volume: f64, previous_average_usd: f64) -> Rationale {
    use change_from_previous::{MIN_MULTIPLE, MIN_VOLUME_USD};
    if foreign {
        Rationale::ForeignActivity {
            window_from: day,
            window_to: day,
            foreign_usd: volume,
            previous_average_usd,
            min_multiple: MIN_MULTIPLE,
            min_foreign_usd: MIN_VOLUME_USD,
        }
    } else {
        Rationale::ChangeFromPrevious {
            window_from: day,
            window_to: day,
            volume_usd: volume,
            previous_average_usd,
            min_multiple: MIN_MULTIPLE,
            min_volume_usd: MIN_VOLUME_USD,
        }
    }
}

/// Same or similar amounts on `day`: `count` payments that way, with their total, lowest and
/// highest amounts.
fn similar_rationale(day: Day, direction: Direction, count: u32, usd: [f64; 3]) -> Rationale {
    let [total_usd, lowest_usd, highest_usd] = usd;
    Rationale::SimilarAmounts {
        window_from: window_start(day, similar_amounts::WINDOW_DAYS),
        window_to: day,
        direction,
        count,
        total_usd,
        lowest_usd,
        highest_usd,
        min_count: similar_amounts::MIN_COUNT,
        max_spread: similar_amounts::MAX_SPREAD,
        min_total_usd: similar_amounts::MIN_TOTAL_USD,
    }
}

/// Activity above expected profile on `day`: money in and out, each as (measured, expected).
fn profile_rationale(day: Day, money_in: [f64; 2], money_out: [f64; 2]) -> Rationale {
    let ([money_in_usd, expected_in_usd], [money_out_usd, expected_out_usd]) =
        (money_in, money_out);
    Rationale::AboveExpectedProfile {
        window_from: day,
        window_to: day,
        money_in_usd,
        expected_in_usd,
        in_over: above_expected_profile::over(money_in_usd, expected_in_usd),
        money_out_usd,
        expected_out_usd,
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
