//! Alerts in the game view (DESIGN.md §6.5): each alert of an open client as it stood at the
//! end of the view's day, and the alert IDs on each transaction. Expected values are from
//! `fixtures/scenarios/fixture/EXPECTED.md`, "Alerts": D's school trip opens `al_1` on day 3
//! and updates it on day 4.

mod common;

use common::{fixture, view_of};
use game::view::{AlertChange, AlertUpdateView, AlertView, GameView, Rationale};
use game::{Action, Decision, DecisionKind, GameId, Prepared, build_view, replay};
use scenario::{
    Alert, AlertId, AlertRule, AlertUpdate, ClientId, Day, Measured, Minute, Scenario, TxnId,
};

fn end_day() -> Action {
    Action::EndDay { decisions: vec![] }
}

/// End the day with a SAR on `client`.
fn sar(client: &str) -> Action {
    Action::EndDay {
        decisions: vec![Decision {
            client: ClientId::new(client),
            decision: DecisionKind::Sar,
            reason: format!("reason {client}"),
        }],
    }
}

/// The view after `actions`, every one of which must be accepted.
fn view(actions: &[Action]) -> GameView {
    view_of(&replay(fixture(), actions).expect("every action is legal"))
}

fn ids(txns: &[&str]) -> Vec<TxnId> {
    txns.iter().map(|t| TxnId::new(*t)).collect()
}

/// The alerts on transaction `id` in `view`.
fn alerts_on(view: &GameView, id: &str) -> Vec<String> {
    let txn = view.transactions.iter().find(|t| t.id.as_str() == id);
    let txn = txn.unwrap_or_else(|| panic!("{id} isn't in the view"));
    txn.alerts.iter().map(|a| a.to_string()).collect()
}

/// D's trip, opened at 17:00 on day 3 (t27 is the latest): days 2 and 3, $11,250 in, $9,100
/// out after the first money in (t17), 81%.
fn opened_on_day_3() -> AlertUpdateView {
    AlertUpdateView {
        day: 3,
        minute: 1020,
        change: AlertChange::Opened,
        txns: ids(&["t17", "t20", "t38", "t39", "t27"]),
        rationale: Rationale::RapidMovement {
            window_from: 2,
            window_to: 3,
            money_in_usd: 11_250.0,
            money_out_usd: 9_100.0,
            share_out: 9_100.0 / 11_250.0,
            min_share_out: 0.8,
            min_money_in_usd: 10_000.0,
        },
    }
}

/// Updated at 17:00 on day 4 (t34): days 3 and 4, $21,250 in, $17,500 out after t38, 82%.
fn updated_on_day_4() -> AlertUpdateView {
    AlertUpdateView {
        day: 4,
        minute: 1020,
        change: AlertChange::Updated,
        txns: ids(&["t32", "t40", "t41", "t34"]),
        rationale: Rationale::RapidMovement {
            window_from: 3,
            window_to: 4,
            money_in_usd: 21_250.0,
            money_out_usd: 17_500.0,
            share_out: 17_500.0 / 21_250.0,
            min_share_out: 0.8,
            min_money_in_usd: 10_000.0,
        },
    }
}

fn al_1(updates: Vec<AlertUpdateView>) -> AlertView {
    AlertView {
        id: AlertId::new("al_1"),
        client: ClientId::new("D"),
        rule: AlertRule::RapidMovement,
        updates,
    }
}

// ── As it stood on the view's day ───────────────────────────────────────────────────────────

#[test]
fn no_alert_has_opened_by_day_2() {
    let v = view(&[]);
    assert_eq!(v.alerts, vec![]);
    assert!(v.transactions.iter().all(|t| t.alerts.is_empty()));
}

#[test]
fn on_day_3_the_alert_is_new_with_its_first_update_only() {
    let v = view(&[end_day()]);
    assert_eq!(v.alerts, vec![al_1(vec![opened_on_day_3()])]);
}

#[test]
fn on_day_4_the_alert_holds_both_updates() {
    let v = view(&[end_day(), end_day()]);
    assert_eq!(
        v.alerts,
        vec![al_1(vec![opened_on_day_3(), updated_on_day_4()])]
    );
}

#[test]
fn an_ended_game_shows_alerts_through_its_last_day() {
    let gave_up_on_3 = view(&[end_day(), Action::GiveUp {}]);
    assert_eq!(gave_up_on_3.alerts, vec![al_1(vec![opened_on_day_3()])]);
}

// ── Alert IDs on transactions ───────────────────────────────────────────────────────────────

#[test]
fn a_transaction_carries_an_alert_from_the_day_its_update_reaches_the_player() {
    // t17 is a day-2 payment that the day-3 update adds; t09, out before any money came in,
    // is in no alert.
    assert_eq!(alerts_on(&view(&[]), "t17"), Vec::<String>::new());
    assert_eq!(alerts_on(&view(&[end_day()]), "t17"), ["al_1"]);
    assert_eq!(alerts_on(&view(&[end_day()]), "t09"), Vec::<String>::new());
    assert_eq!(alerts_on(&view(&[end_day()]), "t39"), ["al_1"]);
    assert_eq!(alerts_on(&view(&[end_day(), end_day()]), "t41"), ["al_1"]);
}

#[test]
fn transactions_in_no_alert_carry_none() {
    let v = view(&[end_day(), end_day()]);
    // t02 is D's on day 1, outside every window; t21 is E's.
    assert_eq!(alerts_on(&v, "t02"), Vec::<String>::new());
    assert_eq!(alerts_on(&v, "t21"), Vec::<String>::new());
}

// ── Open clients only ───────────────────────────────────────────────────────────────────────

#[test]
fn a_cleared_client_has_no_alerts_and_no_transaction_carries_one() {
    // A wrong SAR on D at the end of day 2 clears it before its alert opens.
    let v = view(&[sar("D"), end_day()]);
    assert_eq!(v.alerts, vec![]);
    assert!(v.transactions.iter().all(|t| t.alerts.is_empty()));
}

// ── Order ───────────────────────────────────────────────────────────────────────────────────

fn made_up(id: &str, client: &str, at: &[(Day, Minute)]) -> Alert {
    let updates = at
        .iter()
        .map(|&(day, minute)| AlertUpdate {
            day,
            minute,
            txns: vec![],
            measured: Measured::RapidMovement {
                money_in_usd: 10_000.0,
                money_out_usd: 10_000.0,
            },
        })
        .collect();
    Alert {
        id: AlertId::new(id),
        client: ClientId::new(client),
        rule: AlertRule::RapidMovement,
        updates,
    }
}

#[test]
fn the_most_recently_updated_alert_comes_first_and_ties_keep_rulebook_then_opening_order() {
    // Made-up alerts on the fixture (a view doesn't lint): on day 3, al_2 opened on day 1 but
    // updated at 09:00 on day 3; al_3 opened at 08:00 on day 2; al_4 opened at 17:00 on day 3,
    // the same time as al_1. al_5 opens on day 4, after the view's day.
    let mut scenario: Scenario = fixture().clone();
    scenario.alerts.extend([
        made_up("al_2", "B", &[(1, 600), (3, 540)]),
        made_up("al_3", "A", &[(2, 480)]),
        made_up("al_4", "E", &[(3, 1020)]),
        made_up("al_5", "C", &[(4, 60)]),
    ]);
    let prepared = Prepared::new(scenario);
    let game = replay(fixture(), &[end_day()]).unwrap();
    let v = build_view(&prepared, &GameId::new("g1"), &game);
    let order: Vec<&str> = v.alerts.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(order, ["al_1", "al_4", "al_2", "al_3"]);
}

// ── New or updated ──────────────────────────────────────────────────────────────────────────

#[test]
fn an_alert_is_new_through_its_first_day_and_updated_on_a_later_one() {
    // Made up: al_2 opens at 09:00 on day 2, adds to itself at 15:00 the same day and again at
    // 10:00 on day 3. Both day 2 updates are its opening; only day 3's is an update.
    let mut scenario: Scenario = fixture().clone();
    scenario
        .alerts
        .push(made_up("al_2", "B", &[(2, 540), (2, 900), (3, 600)]));
    let prepared = Prepared::new(scenario);
    let changes = |actions: &[Action]| -> Vec<AlertChange> {
        let game = replay(fixture(), actions).unwrap();
        let v = build_view(&prepared, &GameId::new("g1"), &game);
        let al_2 = v.alerts.iter().find(|a| a.id.as_str() == "al_2").unwrap();
        al_2.updates.iter().map(|u| u.change).collect()
    };
    assert_eq!(changes(&[]), [AlertChange::Opened, AlertChange::Opened]);
    assert_eq!(
        changes(&[end_day()]),
        [
            AlertChange::Opened,
            AlertChange::Opened,
            AlertChange::Updated
        ]
    );
}
