//! Alerts in the game view (DESIGN.md §6.5): each alert of an open client as it stood at the
//! end of the view's day, and the alert IDs on each transaction. Expected values are from
//! `fixtures/scenarios/fixture/EXPECTED.md`, "Alerts": every client's card alerts by day 2, and
//! D's school trip opens rapid movement's `al_9` on day 3 and updates it on day 4.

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

fn al_9(updates: Vec<AlertUpdateView>) -> AlertView {
    AlertView {
        id: AlertId::new("al_9"),
        client: ClientId::new("D"),
        rule: AlertRule::RapidMovement,
        updates,
    }
}

/// The IDs of the alerts in `view`, in its order.
fn order(view: &GameView) -> Vec<&str> {
    view.alerts.iter().map(|a| a.id.as_str()).collect()
}

/// The alert with `id` in `view`.
fn alert<'v>(view: &'v GameView, id: &str) -> &'v AlertView {
    let found = view.alerts.iter().find(|a| a.id.as_str() == id);
    found.unwrap_or_else(|| panic!("{id} isn't in the view"))
}

// ── As it stood on the view's day ───────────────────────────────────────────────────────────

#[test]
fn on_day_2_every_client_has_an_alert_most_recently_updated_first() {
    // Latest updates: al_4 (E) 16:10 on day 2, al_5 (C) 11:00, al_2 (D) 08:00, al_1 (A) 06:00,
    // al_3 (B) 09:00 on day 1.
    let v = view(&[]);
    assert_eq!(order(&v), ["al_4", "al_5", "al_2", "al_1", "al_3"]);
}

#[test]
fn on_day_3_the_alert_is_new_with_its_first_update_only() {
    let v = view(&[end_day()]);
    assert_eq!(alert(&v, "al_9"), &al_9(vec![opened_on_day_3()]));
}

#[test]
fn on_day_3_ties_keep_rulebook_order_then_opening_order() {
    // At 17:00: rapid movement al_9, D's profile al_2, change al_10. Then al_8 (15:00), al_7
    // (11:30), al_4 (09:05); at 06:00 A's profile al_1 before its round amounts al_6; al_5 and
    // al_3 not updated since.
    let v = view(&[end_day()]);
    assert_eq!(
        order(&v),
        [
            "al_9", "al_2", "al_10", "al_8", "al_7", "al_4", "al_1", "al_6", "al_5", "al_3"
        ]
    );
}

#[test]
fn on_day_4_the_alert_holds_both_updates() {
    let v = view(&[end_day(), end_day()]);
    assert_eq!(
        alert(&v, "al_9"),
        &al_9(vec![opened_on_day_3(), updated_on_day_4()])
    );
}

#[test]
fn an_ended_game_shows_alerts_through_its_last_day() {
    let gave_up_on_3 = view(&[end_day(), Action::GiveUp {}]);
    assert_eq!(alert(&gave_up_on_3, "al_9"), &al_9(vec![opened_on_day_3()]));
    assert_eq!(gave_up_on_3.alerts.len(), 10);
}

// ── Each rule's rationale ───────────────────────────────────────────────────────────────────

#[test]
fn a_profile_rationale_says_which_way_went_over() {
    // al_2, D on day 3: $10,625 in against $625 a day, $9,100 out against $437.50; both over
    // 150%. On day 1 only the $700 out was over.
    let v = view(&[end_day()]);
    let updates = &alert(&v, "al_2").updates;
    assert_eq!(
        updates[2].rationale,
        Rationale::AboveExpectedProfile {
            window_from: 3,
            window_to: 3,
            money_in_usd: 10_625.0,
            expected_in_usd: 625.0,
            in_over: true,
            money_out_usd: 9_100.0,
            expected_out_usd: 437.5,
            out_over: true,
            max_share: 1.5,
        }
    );
    let Rationale::AboveExpectedProfile {
        in_over, out_over, ..
    } = updates[0].rationale
    else {
        panic!("a profile rationale");
    };
    assert_eq!((in_over, out_over), (false, true));
}

#[test]
fn change_and_round_rationales_carry_their_thresholds() {
    // al_10, D on day 3: $19,725 against $1,325 a day before. al_8, D: five round amounts in
    // days 1–3.
    let v = view(&[end_day()]);
    assert_eq!(
        alert(&v, "al_10").updates[0].rationale,
        Rationale::ChangeFromPrevious {
            window_from: 3,
            window_to: 3,
            volume_usd: 19_725.0,
            previous_average_usd: 1_325.0,
            min_multiple: 3.0,
            min_volume_usd: 10_000.0,
        }
    );
    assert_eq!(
        alert(&v, "al_8").updates[0].rationale,
        Rationale::RoundAmounts {
            window_from: 1,
            window_to: 3,
            count: 5,
            min_count: 3,
            unit: 1_000.0,
        }
    );
}

// ── Alert IDs on transactions ───────────────────────────────────────────────────────────────

/// The alerts on transaction `id`, sorted.
fn sorted_alerts_on(view: &GameView, id: &str) -> Vec<String> {
    let mut on = alerts_on(view, id);
    on.sort();
    on
}

#[test]
fn a_transaction_carries_an_alert_from_the_day_its_update_reaches_the_player() {
    // t17, D's £500 in on day 2, is in no day-2 alert (only D's money out was over its card);
    // the day-3 rapid movement update adds it.
    assert_eq!(alerts_on(&view(&[]), "t17"), Vec::<String>::new());
    assert_eq!(alerts_on(&view(&[end_day()]), "t17"), ["al_9"]);
    // t09, D's A$1,000 out on day 2: over its card on day 2, a round amount from day 3.
    assert_eq!(alerts_on(&view(&[]), "t09"), ["al_2"]);
    assert_eq!(
        sorted_alerts_on(&view(&[end_day()]), "t09"),
        ["al_2", "al_8"]
    );
    assert_eq!(
        sorted_alerts_on(&view(&[end_day()]), "t39"),
        ["al_10", "al_2", "al_8", "al_9"]
    );
    assert_eq!(
        sorted_alerts_on(&view(&[end_day(), end_day()]), "t41"),
        ["al_2", "al_8", "al_9"]
    );
}

#[test]
fn transactions_in_no_alert_carry_none() {
    let v = view(&[end_day(), end_day()]);
    // t07 is A's £100 in, within its card; t21 is between E's own accounts; t25 is E's £50 in.
    assert_eq!(alerts_on(&v, "t07"), Vec::<String>::new());
    assert_eq!(alerts_on(&v, "t21"), Vec::<String>::new());
    assert_eq!(alerts_on(&v, "t25"), Vec::<String>::new());
}

// ── Open clients only ───────────────────────────────────────────────────────────────────────

#[test]
fn a_cleared_client_has_no_alerts_and_no_transaction_carries_one() {
    // A wrong SAR on D at the end of day 2 clears it: on day 4 none of its alerts shows, and
    // every alert on a transaction is one in the view. A's al_1 and al_6 were updated at 06:00
    // on day 4, E's al_4 at 00:40, B's al_7 on day 3.
    let v = view(&[sar("D"), end_day()]);
    assert!(v.alerts.iter().all(|a| a.client.as_str() != "D"));
    assert_eq!(order(&v), ["al_1", "al_6", "al_4", "al_7", "al_5", "al_3"]);
    let shown: Vec<&AlertId> = v.alerts.iter().map(|a| &a.id).collect();
    assert!(
        v.transactions
            .iter()
            .flat_map(|t| &t.alerts)
            .all(|a| shown.contains(&a))
    );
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
    // Made-up alerts on the fixture's rapid movement alert alone, renamed al_1 (a view doesn't
    // lint): on day 3, al_2 opened on day 1 but updated at 09:00 on day 3; al_3 opened at 08:00
    // on day 2; al_4 opened at 17:00 on day 3, the same time as al_1. al_5 opens on day 4, after
    // the view's day.
    let mut scenario: Scenario = fixture().clone();
    let mut rapid = scenario.alerts[8].clone();
    rapid.id = AlertId::new("al_1");
    scenario.alerts = vec![rapid];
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
    // Made up: al_x opens at 09:00 on day 2, adds to itself at 15:00 the same day and again at
    // 10:00 on day 3. Both day 2 updates are its opening; only day 3's is an update.
    let mut scenario: Scenario = fixture().clone();
    scenario
        .alerts
        .push(made_up("al_x", "B", &[(2, 540), (2, 900), (3, 600)]));
    let prepared = Prepared::new(scenario);
    let changes = |actions: &[Action]| -> Vec<AlertChange> {
        let game = replay(fixture(), actions).unwrap();
        let v = build_view(&prepared, &GameId::new("g1"), &game);
        alert(&v, "al_x").updates.iter().map(|u| u.change).collect()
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
