//! Alerts in the view (DESIGN.md §6.5): each open client's alert as it stood at the end of the
//! view's day, built from the updates the scenario file holds.

use std::collections::HashMap;

use scenario::alerts::{rapid_movement, window_start};
use scenario::{Alert, AlertId, AlertUpdate, ClientId, Day, Measured, Scenario, TxnId};

use crate::view::{AlertChange, AlertUpdateView, AlertView, Rationale, TxnView};

/// The alerts of clients not in `closed`, with their updates through `day`, most recently
/// updated first. Ties keep the scenario's order: rulebook order, then the order they opened.
pub(crate) fn alert_views(scenario: &Scenario, day: Day, closed: &[ClientId]) -> Vec<AlertView> {
    let mut views: Vec<AlertView> = scenario
        .alerts
        .iter()
        .filter(|alert| !closed.contains(&alert.client))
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

/// The measured numbers against the rule's thresholds.
fn rationale(update: &AlertUpdate) -> Rationale {
    match update.measured {
        Measured::RapidMovement {
            money_in_usd,
            money_out_usd,
        } => Rationale::RapidMovement {
            window_from: window_start(update.day, rapid_movement::WINDOW_DAYS),
            window_to: update.day,
            money_in_usd,
            money_out_usd,
            share_out: money_out_usd / money_in_usd,
            min_share_out: rapid_movement::MIN_SHARE_OUT,
            min_money_in_usd: rapid_movement::MIN_MONEY_IN_USD,
        },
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
