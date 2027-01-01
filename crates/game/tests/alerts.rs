//! Alerts in the game view (DESIGN.md §6.5): each alert of an open client as it stood at the
//! end of the view's day, and the alert IDs on each transaction. Expected values are from
//! `fixtures/scenarios/fixture/EXPECTED.md`, "Alerts": every client's card alerts by day 2, and
//! D's school trip opens rapid movement's `al_9` on day 3 and updates it on day 4. Amounts are in
//! pounds, the fixture's home currency, at $1.25; the rules' $10,000 is £8,000.

mod common;

use common::{fixture, view_of};
use game::view::{AlertChange, AlertUpdateView, AlertView, GameView, Rationale};
use game::{Action, Decision, DecisionKind, GameId, Prepared, build_view, replay};
use scenario::{
    Alert, AlertId, AlertRule, AlertUpdate, ClientId, Currency, Day, Direction, Measured, Minute,
    Scenario, TxnId,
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

/// D's trip, opened at 17:00 on day 3 (t27 is the latest): days 2 and 3, £9,000 in, £7,280
/// out after the first money in (t17), 81%.
fn opened_on_day_3() -> AlertUpdateView {
    AlertUpdateView {
        day: 3,
        minute: 1020,
        change: AlertChange::Opened,
        txns: ids(&["t17", "t20", "t38", "t39", "t27"]),
        counted: ids(&["t17", "t20", "t38", "t39", "t27"]),
        singled_out: vec![],
        rationale: Rationale::RapidMovement {
            window_from: 2,
            window_to: 3,
            money_in_home: 9_000.0,
            money_out_home: 7_280.0,
            share_out: 7_280.0 / 9_000.0,
            min_share_out: 0.8,
            min_money_in_home: 8_000.0,
        },
    }
}

/// Updated at 17:00 on day 4 (t34): days 3 and 4, £17,000 in, £14,000 out after t38, 82%. It no
/// longer counts t17, from day 2, or t20, out before t38 came in.
fn updated_on_day_4() -> AlertUpdateView {
    AlertUpdateView {
        day: 4,
        minute: 1020,
        change: AlertChange::Updated,
        txns: ids(&["t32", "t40", "t41", "t34"]),
        counted: ids(&["t38", "t39", "t27", "t32", "t40", "t41", "t34"]),
        singled_out: vec![],
        rationale: Rationale::RapidMovement {
            window_from: 3,
            window_to: 4,
            money_in_home: 17_000.0,
            money_out_home: 14_000.0,
            share_out: 14_000.0 / 17_000.0,
            min_share_out: 0.8,
            min_money_in_home: 8_000.0,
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
    // al_2, D on day 3: £8,500 in against £500 a day, £7,280 out against £350; both over
    // 150%. On day 1 only the £560 out was over.
    let v = view(&[end_day()]);
    let updates = &alert(&v, "al_2").updates;
    assert_eq!(
        updates[2].rationale,
        Rationale::AboveExpectedProfile {
            window_from: 3,
            window_to: 3,
            money_in_home: 8_500.0,
            expected_in_home: 500.0,
            in_over: true,
            money_out_home: 7_280.0,
            expected_out_home: 350.0,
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
    // al_10, D on day 3: £15,780 against £1,060 a day before. al_8, D: five round amounts in
    // days 1–3.
    let v = view(&[end_day()]);
    assert_eq!(
        alert(&v, "al_10").updates[0].rationale,
        Rationale::ChangeFromPrevious {
            window_from: 3,
            window_to: 3,
            volume_home: 15_780.0,
            previous_average_home: 1_060.0,
            min_multiple: 3.0,
            min_volume_home: 8_000.0,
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

/// The update the player sees when `client`'s only alert is made up to have measured `measured`
/// on day 3 over `txns` (a view doesn't lint).
fn made_up_update(client: &str, measured: Measured, txns: &[&str]) -> AlertUpdateView {
    let mut scenario: Scenario = fixture().clone();
    scenario.alerts.truncate(1);
    scenario.alerts[0].client = ClientId::new(client);
    scenario.alerts[0].updates = vec![AlertUpdate {
        day: 3,
        minute: 1020,
        txns: ids(txns),
        measured,
    }];
    let game = replay(fixture(), &[end_day()]).expect("legal");
    let view = build_view(&Prepared::new(scenario), &GameId::new("g1"), 0, &game);
    view.alerts[0].updates[0].clone()
}

#[test]
fn a_foreign_rationale_is_in_pounds_and_names_the_currencies() {
    // t20 and t39 are in A$; t21 is pounds into euros. The home currency isn't foreign. $9,100
    // against $700 a day before.
    let measured = Measured::ForeignActivity {
        foreign_usd: 9_100.0,
        previous_average_usd: 700.0,
    };
    assert_eq!(
        made_up_update("D", measured, &["t20", "t21", "t39"]).rationale,
        Rationale::ForeignActivity {
            window_from: 3,
            window_to: 3,
            foreign_home: 7_280.0,
            currencies: vec![Currency::AUD, Currency::EUR],
            previous_average_home: 560.0,
            min_multiple: 3.0,
            min_foreign_home: 8_000.0,
        }
    );
}

#[test]
fn a_similar_amounts_rationale_is_in_pounds() {
    let measured = Measured::SimilarAmounts {
        direction: Direction::In,
        count: 5,
        total_usd: 12_500.0,
        lowest_usd: 2_400.0,
        highest_usd: 2_600.0,
    };
    let Rationale::SimilarAmounts {
        total_home,
        lowest_home,
        highest_home,
        min_total_home,
        ..
    } = made_up_update("D", measured, &["t38"]).rationale
    else {
        panic!("a similar amounts rationale");
    };
    assert_eq!(
        [total_home, lowest_home, highest_home, min_total_home],
        [10_000.0, 1_920.0, 2_080.0, 8_000.0]
    );
}

#[test]
fn a_funnel_rationale_counts_who_was_first_seen_that_day() {
    // Of whom D dealt with on day 3, only the school (t38) is from day 3. B first dealt with both
    // the landlord (t23) and A (t24) then.
    let funnel_in = Measured::FunnelIn {
        senders: 7,
        new_senders: 4,
    };
    assert_eq!(
        made_up_update("D", funnel_in, &["t20", "t38", "t39", "t27"]).rationale,
        Rationale::FunnelIn {
            window_from: 1,
            window_to: 3,
            senders: 7,
            new_senders: 4,
            new_today: 1,
            min_senders: 5,
            min_new: 3,
        }
    );
    let funnel_out = Measured::FunnelOut {
        recipients: 6,
        new_recipients: 5,
    };
    assert_eq!(
        made_up_update("B", funnel_out, &["t23", "t24"]).rationale,
        Rationale::FunnelOut {
            window_from: 1,
            window_to: 3,
            recipients: 6,
            new_recipients: 5,
            new_today: 2,
            min_recipients: 5,
            min_new: 3,
        }
    );
}

// ── The payments an alert singles out ───────────────────────────────────────────────────────

/// What each of an alert's updates singles out in `view`.
fn singled_out<'v>(view: &'v GameView, id: &str) -> Vec<Vec<&'v str>> {
    let updates = &alert(view, id).updates;
    updates
        .iter()
        .map(|u| u.singled_out.iter().map(|t| t.as_str()).collect())
        .collect()
}

#[test]
fn round_amounts_single_out_the_payments_each_update_adds() {
    // al_8, D: five by day 3, then three more on day 4.
    let v = view(&[end_day(), end_day()]);
    assert_eq!(
        singled_out(&v, "al_8"),
        [
            vec!["t02", "t09", "t20", "t38", "t39"],
            vec!["t32", "t40", "t41"]
        ]
    );
}

#[test]
fn alerts_on_the_clients_whole_day_single_out_nothing() {
    // D's profile al_2, on days 1 to 3, and its change al_10, on day 3.
    let v = view(&[end_day()]);
    assert_eq!(singled_out(&v, "al_2"), [vec![""; 0], vec![], vec![]]);
    assert_eq!(singled_out(&v, "al_10"), [vec![""; 0]]);
}

#[test]
fn a_funnel_singles_out_payments_with_new_counterparties_only() {
    // The tours (t20, t39) and the card company (t27) were first seen on day 1, the school (t38)
    // on day 3.
    let txns = ["t20", "t38", "t39", "t27"];
    let funnel_in = Measured::FunnelIn {
        senders: 5,
        new_senders: 3,
    };
    let funnel_out = Measured::FunnelOut {
        recipients: 5,
        new_recipients: 3,
    };
    for funnel in [funnel_in, funnel_out] {
        let update = made_up_update("D", funnel, &txns);
        assert_eq!(update.singled_out, ids(&["t38"]));
    }
}

#[test]
fn a_funnel_judges_a_counterparty_new_to_its_own_client() {
    // t24, B paying A on day 3: B is new to A, and A to B, though both moved money on day 1.
    let funnel = Measured::FunnelIn {
        senders: 5,
        new_senders: 3,
    };
    let update = made_up_update("A", funnel, &["t19", "t24"]);
    assert_eq!(update.singled_out, ids(&["t24"]));
}

#[test]
fn similar_amounts_single_out_every_payment() {
    let measured = Measured::SimilarAmounts {
        direction: Direction::In,
        count: 3,
        total_usd: 12_500.0,
        lowest_usd: 2_400.0,
        highest_usd: 2_600.0,
    };
    let update = made_up_update("D", measured, &["t38", "t27"]);
    assert_eq!(update.singled_out, ids(&["t38", "t27"]));
}

#[test]
fn foreign_activity_singles_out_every_payment_it_counts() {
    // An alert that holds only the foreign payments of D's day 3: t20 and t39, in A$.
    let measured = Measured::ForeignActivity {
        foreign_usd: 9_100.0,
        previous_average_usd: 700.0,
    };
    let update = made_up_update("D", measured, &["t20", "t39"]);
    assert_eq!(update.singled_out, ids(&["t20", "t39"]));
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
    let v = build_view(&prepared, &GameId::new("g1"), 0, &game);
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
        let v = build_view(&prepared, &GameId::new("g1"), 0, &game);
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
