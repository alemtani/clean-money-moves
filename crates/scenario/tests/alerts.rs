//! The alert rulebook (PRD §3.8): each rule at its thresholds and just past them, its window, and
//! how breaches on consecutive days update one alert.
//!
//! Each test puts a few payments, in GBP at $1.25 a pound, on the fixture's accounts. Expected
//! values are worked out by hand in the comments; the fixture's own alerts are in
//! `fixtures/scenarios/fixture/EXPECTED.md`, "Alerts".

mod common;

use common::{fixture_path, fixture_value};
use scenario::alerts::{
    RULEBOOK_VERSION, compute, compute_rules, open_days, rulebook, window_start,
};
use scenario::{
    Alert, AlertId, AlertRule, AlertUpdate, ClientId, Day, Measured, Minute, Scenario, TxnId,
    from_json, load_file,
};
use serde_json::{Value, json};

/// A payment of `gbp` pounds from one account to another.
fn pay(id: &str, day: Day, minute: Minute, from: &str, to: &str, gbp: f64) -> Value {
    json!({
        "id": id, "day": day, "minute": minute, "from": from, "to": to,
        "amount_paid": gbp, "currency_paid": "GBP",
        "amount_received": gbp, "currency_received": "GBP",
        "format": "wire", "reference": "TEST"
    })
}

/// D, the travel agent, is paid by a school and pays a tour operator.
fn into_d(id: &str, day: Day, minute: Minute, gbp: f64) -> Value {
    pay(id, day, minute, "acc_x_school", "acc_d1", gbp)
}

fn out_of_d(id: &str, day: Day, minute: Minute, gbp: f64) -> Value {
    pay(id, day, minute, "acc_d1", "acc_x_tours", gbp)
}

/// The alerts `rule` raises on the fixture with `txns` in place of its transactions.
fn raised(rule: AlertRule, txns: Vec<Value>) -> Vec<Alert> {
    let mut v = fixture_value();
    v["transactions"] = Value::Array(txns);
    v["alerts"] = json!([]);
    let scenario: Scenario = from_json(&v.to_string()).expect("the edited fixture parses");
    compute_rules(&scenario, &[rule])
}

/// Rapid movement's alerts on the fixture with `txns` in place of its transactions.
fn alerts_on(txns: Vec<Value>) -> Vec<Alert> {
    raised(AlertRule::RapidMovement, txns)
}

fn update(day: Day, minute: Minute, txns: &[&str], money_in: f64, money_out: f64) -> AlertUpdate {
    AlertUpdate {
        day,
        minute,
        txns: txns.iter().map(|t| TxnId::new(*t)).collect(),
        measured: Measured::RapidMovement {
            money_in_usd: money_in,
            money_out_usd: money_out,
        },
    }
}

fn alert(id: &str, client: &str, updates: Vec<AlertUpdate>) -> Alert {
    Alert {
        id: AlertId::new(id),
        client: ClientId::new(client),
        rule: AlertRule::RapidMovement,
        updates,
    }
}

// ── Thresholds ──────────────────────────────────────────────────────────────────────────────

#[test]
fn fires_at_exactly_80_percent_of_exactly_10000_dollars() {
    // £8,000 in = $10,000; £6,400 out = $8,000, 80% of it.
    let alerts = alerts_on(vec![
        into_d("i1", 1, 600, 8000.0),
        out_of_d("o1", 1, 900, 6400.0),
    ]);
    assert_eq!(
        alerts,
        vec![alert(
            "al_1",
            "D",
            vec![update(1, 900, &["i1", "o1"], 10_000.0, 8_000.0)]
        )]
    );
}

#[test]
fn does_not_fire_just_under_80_percent() {
    // £6,399.99 out = $7,999.9875, just under 80% of $10,000.
    let alerts = alerts_on(vec![
        into_d("i1", 1, 600, 8000.0),
        out_of_d("o1", 1, 900, 6399.99),
    ]);
    assert_eq!(alerts, vec![]);
}

#[test]
fn does_not_fire_just_under_10000_dollars_in() {
    // £7,999.99 in = $9,999.9875, all of it out again.
    let alerts = alerts_on(vec![
        into_d("i1", 1, 600, 7999.99),
        out_of_d("o1", 1, 900, 7999.99),
    ]);
    assert_eq!(alerts, vec![]);
}

#[test]
fn money_in_is_what_was_received_and_money_out_what_was_paid() {
    // D receives $10,010 for a payer's £8,000, and pays out £6,410 = $8,012.50 as A$11,000.
    // Measured on D's side: 80.04%, so it fires.
    let mut paid_in = into_d("i1", 1, 600, 8000.0);
    paid_in["amount_received"] = json!(10010.0);
    paid_in["currency_received"] = json!("USD");
    let mut paid_out = out_of_d("o1", 1, 900, 6410.0);
    paid_out["amount_received"] = json!(11000.0);
    paid_out["currency_received"] = json!("AUD");
    let alerts = alerts_on(vec![paid_in, paid_out]);
    assert_eq!(
        alerts,
        vec![alert(
            "al_1",
            "D",
            vec![update(1, 900, &["i1", "o1"], 10_010.0, 8_012.5)]
        )]
    );
}

#[test]
fn a_move_between_a_clients_own_accounts_is_neither_in_nor_out() {
    // C's £8,000 in moves to its second account: nothing went out.
    let alerts = alerts_on(vec![
        pay("i1", 1, 600, "acc_x_school", "acc_c1", 8000.0),
        pay("m1", 1, 700, "acc_c1", "acc_c2", 8000.0),
    ]);
    assert_eq!(alerts, vec![]);
}

#[test]
fn a_payment_to_another_client_is_money_out_for_one_and_in_for_the_other() {
    // B gets £8,000 and pays it all to A: B's money moved on; A only received.
    let alerts = alerts_on(vec![
        pay("i1", 1, 600, "acc_x_school", "acc_b1", 8000.0),
        pay("o1", 1, 700, "acc_b1", "acc_a1", 8000.0),
    ]);
    assert_eq!(
        alerts,
        vec![alert(
            "al_1",
            "B",
            vec![update(1, 700, &["i1", "o1"], 10_000.0, 10_000.0)]
        )]
    );
}

// ── Out after in ────────────────────────────────────────────────────────────────────────────

#[test]
fn money_out_before_any_money_in_does_not_count() {
    // £8,000 goes out at 08:20 and £8,000 comes in at 10:00: nothing went out after it came in.
    let alerts = alerts_on(vec![
        out_of_d("o1", 1, 500, 8000.0),
        into_d("i1", 1, 600, 8000.0),
    ]);
    assert_eq!(alerts, vec![]);
}

#[test]
fn money_out_counts_from_the_first_money_in_of_the_window() {
    // Out £1,000 at 08:00 (before anything came in), in £8,000 at 10:00, out £6,400 at 15:00:
    // $10,000 in, and only the later $8,000 out, 80%. The earlier payment isn't in the alert.
    let alerts = alerts_on(vec![
        out_of_d("o0", 1, 480, 1000.0),
        into_d("i1", 1, 600, 8000.0),
        out_of_d("o1", 1, 900, 6400.0),
    ]);
    assert_eq!(
        alerts,
        vec![alert(
            "al_1",
            "D",
            vec![update(1, 900, &["i1", "o1"], 10_000.0, 8_000.0)]
        )]
    );
}

#[test]
fn the_alert_holds_every_payment_the_totals_count() {
    // $10,000 in at 10:00; out $5,000 at 11:40, $3,750 at 13:20, $2,500 at 15:00: $11,250 out.
    // Like a real alert, it lists everything the totals were built from, not only what reaches
    // 80%.
    let alerts = alerts_on(vec![
        into_d("i1", 1, 600, 8000.0),
        out_of_d("o1", 1, 700, 4000.0),
        out_of_d("o2", 1, 800, 3000.0),
        out_of_d("o3", 1, 900, 2000.0),
    ]);
    assert_eq!(
        alerts,
        vec![alert(
            "al_1",
            "D",
            vec![update(
                1,
                900,
                &["i1", "o1", "o2", "o3"],
                10_000.0,
                11_250.0
            )]
        )]
    );
}

// ── The window ──────────────────────────────────────────────────────────────────────────────

#[test]
fn money_out_the_next_day_is_within_the_window() {
    // Day 2 measures days 1 and 2: $10,000 in, $10,000 out.
    let alerts = alerts_on(vec![
        into_d("i1", 1, 600, 8000.0),
        out_of_d("o1", 2, 300, 8000.0),
    ]);
    assert_eq!(
        alerts,
        vec![alert(
            "al_1",
            "D",
            vec![update(2, 300, &["i1", "o1"], 10_000.0, 10_000.0)]
        )]
    );
}

#[test]
fn money_out_two_days_later_is_outside_the_window() {
    // Day 3 measures days 2 and 3 only: nothing in.
    let alerts = alerts_on(vec![
        into_d("i1", 1, 600, 8000.0),
        out_of_d("o1", 3, 300, 8000.0),
    ]);
    assert_eq!(alerts, vec![]);
}

#[test]
fn the_window_starts_the_day_before_and_never_before_day_1() {
    assert_eq!(window_start(1, 2), 1);
    assert_eq!(window_start(2, 2), 1);
    assert_eq!(window_start(5, 2), 4);
    assert_eq!(window_start(5, 3), 3);
}

// ── Updates ─────────────────────────────────────────────────────────────────────────────────

#[test]
fn a_breach_the_next_day_updates_the_alert_with_the_new_transactions() {
    // Day 1: $10,000 in, $10,000 out. Day 2 measures days 1 and 2: $20,000 in, $20,000 out, and
    // adds only day 2's payments.
    let alerts = alerts_on(vec![
        into_d("i1", 1, 600, 8000.0),
        out_of_d("o1", 1, 900, 8000.0),
        into_d("i2", 2, 600, 8000.0),
        out_of_d("o2", 2, 800, 8000.0),
    ]);
    assert_eq!(
        alerts,
        vec![alert(
            "al_1",
            "D",
            vec![
                update(1, 900, &["i1", "o1"], 10_000.0, 10_000.0),
                update(2, 800, &["i2", "o2"], 20_000.0, 20_000.0),
            ]
        )]
    );
}

#[test]
fn a_day_without_payments_adds_no_update() {
    // Days 1 and 2 still breach, but day 2 has nothing of D's to add.
    let alerts = alerts_on(vec![
        into_d("i1", 1, 600, 8000.0),
        out_of_d("o1", 1, 900, 8000.0),
    ]);
    assert_eq!(alerts.len(), 1);
    assert_eq!(alerts[0].updates.len(), 1);
}

#[test]
fn a_breach_after_a_day_without_one_opens_a_new_alert() {
    // Day 1 breaches. Day 2 brings £20,000 in and nothing out, so days 1 and 2 are $35,000 in
    // and $10,000 out: no breach. Day 3 measures days 2 and 3: $25,000 in, £20,000 = $25,000
    // out. A new alert, with day 2's and day 3's payments.
    let alerts = alerts_on(vec![
        into_d("i1", 1, 600, 8000.0),
        out_of_d("o1", 1, 900, 8000.0),
        into_d("i2", 2, 600, 20000.0),
        out_of_d("o3", 3, 500, 20000.0),
    ]);
    assert_eq!(
        alerts,
        vec![
            alert(
                "al_1",
                "D",
                vec![update(1, 900, &["i1", "o1"], 10_000.0, 10_000.0)]
            ),
            alert(
                "al_2",
                "D",
                vec![update(3, 500, &["i2", "o3"], 25_000.0, 25_000.0)]
            ),
        ]
    );
}

#[test]
fn a_day_that_breaches_without_a_payment_opens_no_alert() {
    // £20,000 comes in on day 1, and £8,000 comes in and goes out on day 2: $10,000 out of
    // $35,000 is no breach. Days 2 and 3 are $10,000 in and out, but nothing moves on day 3.
    let alerts = alerts_on(vec![
        into_d("i1", 1, 600, 20000.0),
        into_d("i2", 2, 600, 8000.0),
        out_of_d("o2", 2, 900, 8000.0),
    ]);
    assert_eq!(alerts, vec![]);
}

#[test]
fn a_closed_alert_stays_closed_when_a_later_breach_opened_none() {
    // Day 1 breaches, and day 2's £100,000 in ends it: days 1–2 and 2–3 are far under 80%. Days 3
    // and 4 breach, but nothing moves on day 4. Day 5 breaches with its own payments: a new alert.
    let alerts = alerts_on(vec![
        into_d("i1", 1, 600, 8000.0),
        out_of_d("o1", 1, 900, 8000.0),
        into_d("i2", 2, 600, 100000.0),
        into_d("i3", 3, 600, 8000.0),
        out_of_d("o3", 3, 900, 8000.0),
        into_d("i5", 5, 600, 8000.0),
        out_of_d("o5", 5, 900, 8000.0),
    ]);
    assert_eq!(
        alerts,
        vec![
            alert(
                "al_1",
                "D",
                vec![update(1, 900, &["i1", "o1"], 10_000.0, 10_000.0)]
            ),
            alert(
                "al_2",
                "D",
                vec![update(5, 900, &["i5", "o5"], 10_000.0, 10_000.0)]
            ),
        ]
    );
}

#[test]
fn alerts_are_numbered_by_the_day_and_time_they_open_then_client() {
    // B opens at 12:00 on day 1; A and D both at 10:00 on day 2, so A comes first.
    let alerts = alerts_on(vec![
        pay("b_in", 1, 600, "acc_x_employer", "acc_b1", 8000.0),
        pay("b_out", 1, 720, "acc_b1", "acc_x_landlord", 8000.0),
        into_d("d_in", 2, 500, 8000.0),
        out_of_d("d_out", 2, 600, 8000.0),
        pay("a_in", 2, 500, "acc_x_cards", "acc_a1", 8000.0),
        pay("a_out", 2, 600, "acc_a1", "acc_x_flour", 8000.0),
    ]);
    let opened: Vec<(&str, &str)> = alerts
        .iter()
        .map(|a| (a.id.as_str(), a.client.as_str()))
        .collect();
    assert_eq!(opened, vec![("al_1", "B"), ("al_2", "A"), ("al_3", "D")]);
}

// ── The rulebooks ───────────────────────────────────────────────────────────────────────────

#[test]
fn rulebook_1_is_rapid_movement_and_rulebook_2_adds_the_other_seven_in_prd_order() {
    use AlertRule::*;
    assert_eq!(rulebook(1), Some(&[RapidMovement][..]));
    assert_eq!(
        rulebook(2),
        Some(
            &[
                RapidMovement,
                FunnelIn,
                FunnelOut,
                AboveExpectedProfile,
                ChangeFromPrevious,
                SimilarAmounts,
                RoundAmounts,
                ForeignActivity,
            ][..]
        )
    );
    assert_eq!(rulebook(0), None);
    assert_eq!(rulebook(3), None);
    assert_eq!(RULEBOOK_VERSION, 2);
}

// ── The fixture ─────────────────────────────────────────────────────────────────────────────

#[test]
fn the_fixtures_hand_worked_alerts_are_what_the_rulebook_computes() {
    let fixture = load_file(&fixture_path()).unwrap();
    assert_eq!(fixture.rulebook_version, RULEBOOK_VERSION);
    // EXPECTED.md, "Alerts": the stored alerts are worked out by hand there.
    let opened: Vec<(&str, &str, AlertRule, Day, usize)> = fixture
        .alerts
        .iter()
        .map(|a| {
            let first = a.updates[0].day;
            (
                a.id.as_str(),
                a.client.as_str(),
                a.rule,
                first,
                a.updates.len(),
            )
        })
        .collect();
    use AlertRule::*;
    assert_eq!(
        opened,
        [
            ("al_1", "A", AboveExpectedProfile, 1, 5),
            ("al_2", "D", AboveExpectedProfile, 1, 4),
            ("al_3", "B", AboveExpectedProfile, 1, 1),
            ("al_4", "E", AboveExpectedProfile, 1, 5),
            ("al_5", "C", AboveExpectedProfile, 2, 1),
            ("al_6", "A", RoundAmounts, 3, 3),
            ("al_7", "B", AboveExpectedProfile, 3, 1),
            ("al_8", "D", RoundAmounts, 3, 2),
            ("al_9", "D", RapidMovement, 3, 2),
            ("al_10", "D", ChangeFromPrevious, 3, 1),
        ]
    );
    let rapid = vec![alert(
        "al_9",
        "D",
        vec![
            update(
                3,
                1020,
                &["t17", "t20", "t38", "t39", "t27"],
                11_250.0,
                9_100.0,
            ),
            update(4, 1020, &["t32", "t40", "t41", "t34"], 21_250.0, 17_500.0),
        ],
    )];
    assert_eq!(fixture.alerts[8..9], rapid);
    assert_eq!(compute(&fixture), fixture.alerts);
}

#[test]
fn an_alert_is_open_from_its_first_day_until_its_condition_no_longer_holds() {
    // The days of each alert's updates (EXPECTED.md, "The alerts"), plus day 5 for al_8: days 3
    // to 5 still hold six of D's round payments, though none is on day 5. al_9 stops: on days 4
    // and 5, $8,400 of $10,625 went out after the money came in, 79%.
    let fixture = load_file(&fixture_path()).unwrap();
    let open = open_days(&fixture);
    let days: Vec<_> = fixture.alerts.iter().map(|a| open[&a.id].clone()).collect();
    assert_eq!(
        days,
        [
            1..=5,
            1..=4,
            1..=1,
            1..=5,
            2..=2,
            3..=5,
            3..=3,
            3..=5,
            3..=4,
            3..=3
        ]
    );
}
