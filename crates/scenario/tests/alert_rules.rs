//! Rulebook 2's seven other rules (PRD §3.8, DECISIONS.md "Senior analyst game"), each at its
//! thresholds and just past them. Rapid movement and how updates work are in `alerts.rs`.
//!
//! Each test puts a few payments on the fixture's accounts and runs one rule. Amounts are in GBP
//! at $1.25 a pound unless a test says otherwise (AUD $0.70). Expected values are worked out by
//! hand in the comments. D, the travel agent, expects £500 in ($625) and £350 out ($437.50) a
//! day.

mod common;

use common::fixture_value;
use scenario::alerts::{compute_rules, counted, funnel, open_days};
use scenario::{
    Alert, AlertId, AlertRule, AlertUpdate, ClientId, Day, Direction, Measured, Minute, Scenario,
    TxnId, from_json,
};
use serde_json::{Value, json};

/// A payment of `amount` from one account to another, paid and received in `currency`.
fn pay_in(
    id: &str,
    (day, minute): (Day, Minute),
    from: &str,
    to: &str,
    amount: f64,
    currency: &str,
) -> Value {
    json!({
        "id": id, "day": day, "minute": minute, "from": from, "to": to,
        "amount_paid": amount, "currency_paid": currency,
        "amount_received": amount, "currency_received": currency,
        "format": "wire", "reference": "TEST"
    })
}

/// A payment of `gbp` pounds.
fn pay(id: &str, day: Day, minute: Minute, from: &str, to: &str, gbp: f64) -> Value {
    pay_in(id, (day, minute), from, to, gbp, "GBP")
}

/// An outside account, named `name`, at the player's bank. Tests add one per sender they need.
fn outsider(name: &str) -> Value {
    json!({
        "id": name, "bank": "bk_ours", "number": format!("00-00-00 {name}"),
        "holder": { "kind": "external", "name": name }
    })
}

/// D is paid by `from`.
fn into_d(id: &str, day: Day, minute: Minute, from: &str, gbp: f64) -> Value {
    pay(id, day, minute, from, "acc_d1", gbp)
}

/// D pays `to`.
fn out_of_d(id: &str, day: Day, minute: Minute, to: &str, gbp: f64) -> Value {
    pay(id, day, minute, "acc_d1", to, gbp)
}

/// What each update of `rule`'s only alert on the fixture with `txns` counted, by day.
fn counted_by(rule: AlertRule, txns: Vec<Value>) -> Vec<(Day, Vec<String>)> {
    let mut scenario = with_txns(txns);
    scenario.alerts = compute_rules(&scenario, &[rule]);
    let of_alert = &counted(&scenario)[&scenario.alerts[0].id];
    of_alert
        .iter()
        .map(|(day, txns)| (*day, txns.iter().map(TxnId::to_string).collect()))
        .collect()
}

/// The alerts `rule` raises on the fixture with `txns` in place of its transactions, and outside
/// accounts `x1`, `x2`, … added for the senders and recipients the tests need.
fn raised(rule: AlertRule, txns: Vec<Value>) -> Vec<Alert> {
    compute_rules(&with_txns(txns), &[rule])
}

fn with_txns(txns: Vec<Value>) -> Scenario {
    let mut v = fixture_value();
    let accounts = v["accounts"].as_array_mut().unwrap();
    for n in 1..=9 {
        accounts.push(outsider(&format!("x{n}")));
    }
    v["transactions"] = Value::Array(txns);
    v["alerts"] = json!([]);
    from_json(&v.to_string()).expect("the edited fixture parses")
}

fn update(day: Day, minute: Minute, txns: &[&str], measured: Measured) -> AlertUpdate {
    AlertUpdate {
        day,
        minute,
        txns: txns.iter().map(|t| TxnId::new(*t)).collect(),
        measured,
    }
}

fn alert(id: &str, client: &str, rule: AlertRule, updates: Vec<AlertUpdate>) -> Alert {
    Alert {
        id: AlertId::new(id),
        client: ClientId::new(client),
        rule,
        updates,
    }
}

// ── Funnel in and funnel out ────────────────────────────────────────────────────────────────

fn funnel_in(senders: u32, new_senders: u32) -> Measured {
    Measured::FunnelIn {
        senders,
        new_senders,
    }
}

#[test]
fn funnel_in_fires_on_5_senders_3_of_them_new() {
    // x1 and x2 paid D on day 1. Day 2 measures days 1–2: x1 to x5, five senders; x3 to x5 are
    // new (first paid on day 2). The alert holds the window's payments in.
    let alerts = raised(
        AlertRule::FunnelIn,
        vec![
            into_d("a", 1, 600, "x1", 10.0),
            into_d("b", 1, 610, "x2", 10.0),
            into_d("c", 2, 600, "x1", 10.0),
            into_d("d", 2, 610, "x3", 10.0),
            into_d("e", 2, 620, "x4", 10.0),
            into_d("f", 2, 630, "x5", 10.0),
        ],
    );
    assert_eq!(
        alerts,
        vec![alert(
            "al_1",
            "D",
            AlertRule::FunnelIn,
            vec![update(
                2,
                630,
                &["a", "b", "c", "d", "e", "f"],
                funnel_in(5, 3)
            )]
        )]
    );
}

#[test]
fn funnel_in_needs_5_senders() {
    // Four new senders on day 2.
    let alerts = raised(
        AlertRule::FunnelIn,
        vec![
            into_d("a", 2, 600, "x1", 10.0),
            into_d("b", 2, 610, "x2", 10.0),
            into_d("c", 2, 620, "x3", 10.0),
            into_d("d", 2, 630, "x4", 10.0),
        ],
    );
    assert_eq!(alerts, vec![]);
}

#[test]
fn funnel_in_needs_3_new_senders() {
    // x1 to x3 paid on day 1; on day 2 they pay again with x4 and x5: five senders, two new.
    let mut txns: Vec<Value> = (1..=3)
        .map(|n| into_d(&format!("a{n}"), 1, 600, &format!("x{n}"), 10.0))
        .collect();
    txns.extend((1..=5).map(|n| into_d(&format!("b{n}"), 2, 600, &format!("x{n}"), 10.0)));
    assert_eq!(raised(AlertRule::FunnelIn, txns), vec![]);
}

#[test]
fn on_day_1_no_counterparty_is_new() {
    // Five senders on day 1 only: day 1 is history.
    let txns = (1..=5)
        .map(|n| into_d(&format!("a{n}"), 1, 600, &format!("x{n}"), 10.0))
        .collect();
    assert_eq!(raised(AlertRule::FunnelIn, txns), vec![]);
}

#[test]
fn a_sender_first_seen_before_the_window_isnt_new() {
    // x1 to x3 first pay on day 2. Day 5 measures days 3–5: x1 to x3 again, with x4 and x5,
    // five senders but only two new. With x6 as well, six senders and three new.
    let mut txns: Vec<Value> = (1..=3)
        .map(|n| into_d(&format!("a{n}"), 2, 600, &format!("x{n}"), 10.0))
        .collect();
    txns.extend((1..=5).map(|n| into_d(&format!("b{n}"), 5, 600, &format!("x{n}"), 10.0)));
    assert_eq!(raised(AlertRule::FunnelIn, txns.clone()), vec![]);
    txns.push(into_d("b6", 5, 700, "x6", 10.0));
    let alerts = raised(AlertRule::FunnelIn, txns);
    assert_eq!(alerts.len(), 1);
    assert_eq!(alerts[0].updates[0].measured, funnel_in(6, 3));
}

#[test]
fn a_recipient_paid_before_is_no_new_sender() {
    // D pays x1 and x2 on day 1; on day 2 they pay D, with x3 to x5: five senders, three new.
    // Without x5, four senders. Funnel in counts only money in, so day 1's payments aren't held.
    let mut txns = vec![
        out_of_d("o1", 1, 600, "x1", 10.0),
        out_of_d("o2", 1, 610, "x2", 10.0),
    ];
    txns.extend((1..=4).map(|n| into_d(&format!("i{n}"), 2, 600, &format!("x{n}"), 10.0)));
    assert_eq!(raised(AlertRule::FunnelIn, txns.clone()), vec![]);
    txns.push(into_d("i5", 2, 700, "x5", 10.0));
    let alerts = raised(AlertRule::FunnelIn, txns);
    assert_eq!(
        alerts[0].updates[0],
        update(2, 700, &["i1", "i2", "i3", "i4", "i5"], funnel_in(5, 3))
    );
}

#[test]
fn a_counterparty_is_new_within_3_days_but_never_from_day_1() {
    // (first seen, day): day 4's window is days 2 to 4.
    for (first_seen, day, new) in [
        (2, 4, true),
        (2, 5, false),
        (3, 3, true),
        (1, 2, false),
        (1, 3, false),
    ] {
        assert_eq!(
            funnel::is_new(first_seen, day),
            new,
            "{first_seen} on {day}"
        );
    }
}

#[test]
fn funnel_out_fires_on_5_new_recipients_within_3_days() {
    // D pays x1 to x5 on days 2, 3 and 4: day 4 measures days 2–4, five recipients, all new.
    let alerts = raised(
        AlertRule::FunnelOut,
        vec![
            out_of_d("a", 2, 600, "x1", 10.0),
            out_of_d("b", 3, 600, "x2", 10.0),
            out_of_d("c", 3, 610, "x3", 10.0),
            out_of_d("d", 4, 600, "x4", 10.0),
            out_of_d("e", 4, 610, "x5", 10.0),
        ],
    );
    assert_eq!(
        alerts,
        vec![alert(
            "al_1",
            "D",
            AlertRule::FunnelOut,
            vec![update(
                4,
                610,
                &["a", "b", "c", "d", "e"],
                Measured::FunnelOut {
                    recipients: 5,
                    new_recipients: 5
                }
            )]
        )]
    );
}

#[test]
fn funnel_out_looks_back_3_days_only() {
    // As above, but the first payment is on day 1: day 4 measures days 2–4, four recipients.
    let alerts = raised(
        AlertRule::FunnelOut,
        vec![
            out_of_d("a", 1, 600, "x1", 10.0),
            out_of_d("b", 3, 600, "x2", 10.0),
            out_of_d("c", 3, 610, "x3", 10.0),
            out_of_d("d", 4, 600, "x4", 10.0),
            out_of_d("e", 4, 610, "x5", 10.0),
        ],
    );
    assert_eq!(alerts, vec![]);
}

// ── Activity above expected profile ─────────────────────────────────────────────────────────

fn profile(money_in: f64, money_out: f64) -> Measured {
    Measured::AboveExpectedProfile {
        money_in_usd: money_in,
        expected_in_usd: 625.0,
        money_out_usd: money_out,
        expected_out_usd: 437.5,
    }
}

#[test]
fn money_in_just_over_150_percent_of_the_card_fires() {
    // 150% of $625 is $937.50: £750 = $937.50 is not over it, £750.01 = $937.5125 is.
    let at = raised(
        AlertRule::AboveExpectedProfile,
        vec![into_d("i", 1, 600, "x1", 750.0)],
    );
    assert_eq!(at, vec![]);
    let over = raised(
        AlertRule::AboveExpectedProfile,
        vec![into_d("i", 1, 600, "x1", 750.01)],
    );
    assert_eq!(
        over,
        vec![alert(
            "al_1",
            "D",
            AlertRule::AboveExpectedProfile,
            vec![update(1, 600, &["i"], profile(937.5125, 0.0))]
        )]
    );
}

#[test]
fn money_out_is_checked_against_the_cards_money_out() {
    // 150% of $437.50 is $656.25: £525 out is not over it, £525.01 is.
    let at = raised(
        AlertRule::AboveExpectedProfile,
        vec![out_of_d("o", 1, 600, "x1", 525.0)],
    );
    assert_eq!(at, vec![]);
    let over = raised(
        AlertRule::AboveExpectedProfile,
        vec![out_of_d("o", 1, 600, "x1", 525.01)],
    );
    assert_eq!(
        over[0].updates,
        vec![update(1, 600, &["o"], profile(0.0, 656.2625))]
    );
}

#[test]
fn the_alert_holds_the_payments_of_the_way_that_went_over() {
    // £1,000 in ($1,250) is over; £100 out ($125) isn't. Both are measured; only the money in
    // is held.
    let alerts = raised(
        AlertRule::AboveExpectedProfile,
        vec![
            into_d("i", 1, 600, "x1", 1000.0),
            out_of_d("o", 1, 700, "x2", 100.0),
        ],
    );
    assert_eq!(
        alerts[0].updates,
        vec![update(1, 600, &["i"], profile(1250.0, 125.0))]
    );
}

#[test]
fn a_day_over_on_both_ways_holds_both_and_the_next_day_updates() {
    // Day 1: £1,000 in and £1,000 out, both over. Day 2: £1,000 in again.
    let alerts = raised(
        AlertRule::AboveExpectedProfile,
        vec![
            into_d("i1", 1, 600, "x1", 1000.0),
            out_of_d("o1", 1, 700, "x2", 1000.0),
            into_d("i2", 2, 600, "x1", 1000.0),
        ],
    );
    assert_eq!(
        alerts[0].updates,
        vec![
            update(1, 700, &["i1", "o1"], profile(1250.0, 1250.0)),
            update(2, 600, &["i2"], profile(1250.0, 0.0)),
        ]
    );
}

// ── Change from previous activity ───────────────────────────────────────────────────────────

fn change(volume: f64, average: f64) -> Measured {
    Measured::ChangeFromPrevious {
        volume_usd: volume,
        previous_average_usd: average,
    }
}

#[test]
fn a_day_at_3_times_the_previous_average_and_10000_dollars_fires() {
    // Day 1: £3,000 = $3,750. Day 2: £9,000 = $11,250, exactly 3×. £8,999.99 is just under.
    let under = raised(
        AlertRule::ChangeFromPrevious,
        vec![
            into_d("a", 1, 600, "x1", 3000.0),
            into_d("b", 2, 600, "x1", 8999.99),
        ],
    );
    assert_eq!(under, vec![]);
    let at = raised(
        AlertRule::ChangeFromPrevious,
        vec![
            into_d("a", 1, 600, "x1", 3000.0),
            into_d("b", 2, 600, "x1", 9000.0),
        ],
    );
    assert_eq!(
        at,
        vec![alert(
            "al_1",
            "D",
            AlertRule::ChangeFromPrevious,
            vec![update(2, 600, &["b"], change(11_250.0, 3_750.0))]
        )]
    );
}

#[test]
fn a_change_needs_10000_dollars() {
    // Day 1: £100. Day 2: £7,999.99 = $9,999.99, far over 3× but under $10,000.
    let alerts = raised(
        AlertRule::ChangeFromPrevious,
        vec![
            into_d("a", 1, 600, "x1", 100.0),
            into_d("b", 2, 600, "x1", 7999.99),
        ],
    );
    assert_eq!(alerts, vec![]);
}

#[test]
fn day_1_has_no_previous_activity_to_change_from() {
    let alerts = raised(
        AlertRule::ChangeFromPrevious,
        vec![into_d("a", 1, 600, "x1", 80_000.0)],
    );
    assert_eq!(alerts, vec![]);
}

#[test]
fn the_average_counts_quiet_days_and_the_volume_both_ways() {
    // Day 1: £4,000 = $5,000. Day 2: nothing. Day 3: £4,000 in and £4,000 out = $10,000, against
    // an average of $2,500 over days 1 and 2 (3× is $7,500). Leaving out day 2 would make the
    // average $5,000 and 3× $15,000.
    let alerts = raised(
        AlertRule::ChangeFromPrevious,
        vec![
            into_d("a", 1, 600, "x1", 4000.0),
            into_d("b", 3, 600, "x1", 4000.0),
            out_of_d("c", 3, 700, "x2", 4000.0),
        ],
    );
    assert_eq!(
        alerts[0].updates,
        vec![update(3, 700, &["b", "c"], change(10_000.0, 2_500.0))]
    );
}

// ── Same or similar amounts ─────────────────────────────────────────────────────────────────

fn similar(direction: Direction, count: u32, total: f64, low: f64, high: f64) -> Measured {
    Measured::SimilarAmounts {
        direction,
        count,
        total_usd: total,
        lowest_usd: low,
        highest_usd: high,
    }
}

#[test]
fn three_payments_within_5_percent_and_10000_dollars_fire() {
    // £2,700, £2,800 and £2,835 = $3,375, $3,500 and $3,543.75: the highest is exactly 5% over
    // the lowest, and together $10,418.75.
    let alerts = raised(
        AlertRule::SimilarAmounts,
        vec![
            into_d("a", 1, 600, "x1", 2700.0),
            into_d("b", 2, 600, "x2", 2835.0),
            into_d("c", 3, 600, "x3", 2800.0),
        ],
    );
    assert_eq!(
        alerts,
        vec![alert(
            "al_1",
            "D",
            AlertRule::SimilarAmounts,
            vec![update(
                3,
                600,
                &["a", "b", "c"],
                similar(Direction::In, 3, 10_418.75, 3_375.0, 3_543.75)
            )]
        )]
    );
}

#[test]
fn a_payment_just_past_5_percent_is_not_similar() {
    let alerts = raised(
        AlertRule::SimilarAmounts,
        vec![
            into_d("a", 1, 600, "x1", 2700.0),
            into_d("b", 2, 600, "x2", 2835.01),
            into_d("c", 3, 600, "x3", 2800.0),
        ],
    );
    assert_eq!(alerts, vec![]);
}

#[test]
fn similar_payments_need_10000_dollars_together() {
    // 3 × £2,666.66 = $9,999.975.
    let txns = ["a", "b", "c"]
        .iter()
        .map(|id| into_d(id, 1, 600, "x1", 2666.66))
        .collect();
    assert_eq!(raised(AlertRule::SimilarAmounts, txns), vec![]);
}

#[test]
fn money_in_and_money_out_are_grouped_apart() {
    // Two £4,000 in and one £4,000 out: two each way.
    let alerts = raised(
        AlertRule::SimilarAmounts,
        vec![
            into_d("a", 1, 600, "x1", 4000.0),
            into_d("b", 1, 610, "x1", 4000.0),
            out_of_d("c", 1, 620, "x2", 4000.0),
        ],
    );
    assert_eq!(alerts, vec![]);
}

#[test]
fn similar_payments_look_back_3_days() {
    // Days 1, 2 and 4: day 4 measures days 2–4, two payments.
    let alerts = raised(
        AlertRule::SimilarAmounts,
        vec![
            out_of_d("a", 1, 600, "x1", 4000.0),
            out_of_d("b", 2, 600, "x1", 4000.0),
            out_of_d("c", 4, 600, "x1", 4000.0),
        ],
    );
    assert_eq!(alerts, vec![]);
}

#[test]
fn of_two_groups_as_large_the_larger_total_wins() {
    // £3,000, £3,050, £3,100 and £3,200 out on day 1. From £3,000 the group runs to £3,150:
    // three payments, $11,437.50. From £3,050 it runs to £3,202.50: three, $11,687.50, which
    // wins.
    let alerts = raised(
        AlertRule::SimilarAmounts,
        vec![
            out_of_d("a", 1, 600, "x1", 3000.0),
            out_of_d("b", 1, 610, "x1", 3200.0),
            out_of_d("c", 1, 620, "x1", 3050.0),
            out_of_d("d", 1, 630, "x1", 3100.0),
        ],
    );
    assert_eq!(
        alerts[0].updates,
        vec![update(
            1,
            630,
            &["b", "c", "d"],
            similar(Direction::Out, 3, 11_687.5, 3_812.5, 4_000.0)
        )]
    );
}

#[test]
fn the_group_with_more_payments_wins_over_a_larger_total() {
    // Out on day 1: £2,000 to £2,030, four within 5% of £2,000, $10,075 together; and £5,000 to
    // £5,020, three, $18,787.50. The four win. From £2,010 the group is three, $7,575: too small.
    let txns = [2000.0, 2010.0, 2020.0, 2030.0, 5000.0, 5010.0, 5020.0]
        .iter()
        .zip(["a", "b", "c", "d", "e", "f", "g"])
        .zip(600..)
        .map(|((gbp, id), minute)| out_of_d(id, 1, minute, "x1", *gbp))
        .collect();
    let alerts = raised(AlertRule::SimilarAmounts, txns);
    assert_eq!(
        alerts[0].updates,
        vec![update(
            1,
            603,
            &["a", "b", "c", "d"],
            similar(Direction::Out, 4, 10_075.0, 2_500.0, 2_537.5)
        )]
    );
}

#[test]
fn a_larger_group_found_later_replaces_a_smaller_one() {
    // Out on day 1: £5,000 to £5,020, three, $18,787.50; then £6,000 to £6,030, four, $30,075.
    let txns = [5000.0, 5010.0, 5020.0, 6000.0, 6010.0, 6020.0, 6030.0]
        .iter()
        .zip(["a", "b", "c", "d", "e", "f", "g"])
        .zip(600..)
        .map(|((gbp, id), minute)| out_of_d(id, 1, minute, "x1", *gbp))
        .collect();
    let alerts = raised(AlertRule::SimilarAmounts, txns);
    assert_eq!(
        alerts[0].updates,
        vec![update(
            1,
            606,
            &["d", "e", "f", "g"],
            similar(Direction::Out, 4, 30_075.0, 7_500.0, 7_537.5)
        )]
    );
}

#[test]
fn an_alert_whose_payments_change_counts_only_the_ones_it_measured() {
    // £3,000 a day to x1 on days 1 to 4. £4,000 a day to x2 from day 2, so on day 4 it has three
    // too, for more money: it takes over the alert, which still holds x1's. Day 5 adds only b5, and
    // counts it with days 3 and 4's.
    let mut txns: Vec<Value> = (1..=4)
        .map(|day| out_of_d(&format!("a{day}"), day, 600, "x1", 3000.0))
        .collect();
    txns.extend((2..=5).map(|day| out_of_d(&format!("b{day}"), day, 700, "x2", 4000.0)));
    let ids = |ids: [&str; 3]| ids.map(String::from).to_vec();
    assert_eq!(
        counted_by(AlertRule::SimilarAmounts, txns),
        [
            (3, ids(["a1", "a2", "a3"])),
            (4, ids(["b2", "b3", "b4"])),
            (5, ids(["b3", "b4", "b5"])),
        ]
    );
}

#[test]
fn money_in_and_money_out_alerts_each_count_their_own_way() {
    // Both ways have three similar payments on day 1.
    let mut txns: Vec<Value> = ["i1", "i2", "i3"]
        .map(|id| into_d(id, 1, 600, "x1", 3000.0))
        .to_vec();
    txns.extend(["o1", "o2", "o3"].map(|id| out_of_d(id, 1, 700, "x2", 5000.0)));
    let mut scenario = with_txns(txns);
    scenario.alerts = compute_rules(&scenario, &[AlertRule::SimilarAmounts]);
    let counted = counted(&scenario);
    let ids = |ids: [&str; 3]| ids.map(TxnId::new).to_vec();
    assert_eq!(counted[&AlertId::new("al_1")][&1], ids(["i1", "i2", "i3"]));
    assert_eq!(counted[&AlertId::new("al_2")][&1], ids(["o1", "o2", "o3"]));
}

#[test]
fn money_in_and_money_out_alerts_each_stay_open_on_their_own() {
    // Three similar payments in on day 1, then three out on day 2. Each group is in the 3-day
    // window until two days later, with no payment after it but a £1 one on day 5.
    let mut txns: Vec<Value> = ["i1", "i2", "i3"]
        .map(|id| into_d(id, 1, 600, "x1", 3000.0))
        .to_vec();
    txns.extend(["o1", "o2", "o3"].map(|id| out_of_d(id, 2, 700, "x2", 5000.0)));
    txns.push(into_d("z", 5, 600, "x1", 1.0));
    let mut scenario = with_txns(txns);
    scenario.alerts = compute_rules(&scenario, &[AlertRule::SimilarAmounts]);
    let open = open_days(&scenario);
    assert_eq!(open[&AlertId::new("al_1")], 1..=3);
    assert_eq!(open[&AlertId::new("al_2")], 2..=4);
}

// ── Round amounts ───────────────────────────────────────────────────────────────────────────

#[test]
fn three_payments_in_exact_thousands_within_3_days_fire() {
    // £1,000 in on day 1, £2,000 out on day 2, £5,000 in on day 3, and £1,500 between.
    let alerts = raised(
        AlertRule::RoundAmounts,
        vec![
            into_d("a", 1, 600, "x1", 1000.0),
            out_of_d("b", 2, 600, "x2", 2000.0),
            into_d("m", 2, 700, "x1", 1500.0),
            into_d("c", 3, 600, "x1", 5000.0),
        ],
    );
    assert_eq!(
        alerts,
        vec![alert(
            "al_1",
            "D",
            AlertRule::RoundAmounts,
            vec![update(
                3,
                600,
                &["a", "b", "c"],
                Measured::RoundAmounts { count: 3 }
            )]
        )]
    );
}

#[test]
fn a_penny_over_a_thousand_is_not_round() {
    let alerts = raised(
        AlertRule::RoundAmounts,
        vec![
            into_d("a", 1, 600, "x1", 1000.0),
            into_d("b", 1, 610, "x1", 2000.0),
            into_d("c", 1, 620, "x1", 3000.01),
        ],
    );
    assert_eq!(alerts, vec![]);
}

#[test]
fn round_is_the_amount_the_clients_account_sees() {
    // Money in is round in what D receives, money out in what D pays: A$2,000 paid as £1,120
    // received isn't round for D, and £1,120 paid as A$2,000 received isn't either.
    let mut fx_in = into_d("fx_in", 1, 640, "x1", 1120.0);
    fx_in["amount_paid"] = json!(2000.0);
    fx_in["currency_paid"] = json!("AUD");
    let mut fx_out = out_of_d("fx_out", 1, 650, "x2", 1120.0);
    fx_out["amount_received"] = json!(2000.0);
    fx_out["currency_received"] = json!("AUD");
    let txns = vec![
        into_d("a", 1, 600, "x1", 1000.0),
        into_d("b", 1, 610, "x1", 2000.0),
        fx_in,
        fx_out,
    ];
    assert_eq!(raised(AlertRule::RoundAmounts, txns), vec![]);
}

#[test]
fn a_breach_that_adds_no_payment_is_no_update() {
    // Day 1's three thousands fire. Day 2's £1,500 isn't round, so days 0–2 still hold the same
    // three: day 2 breaches, but adds nothing to al_1, so al_1 keeps its one update.
    let alerts = raised(
        AlertRule::RoundAmounts,
        vec![
            into_d("a", 1, 600, "x1", 1000.0),
            into_d("b", 1, 610, "x1", 2000.0),
            into_d("c", 1, 620, "x1", 3000.0),
            into_d("m", 2, 600, "x1", 1500.0),
        ],
    );
    assert_eq!(
        alerts,
        vec![alert(
            "al_1",
            "D",
            AlertRule::RoundAmounts,
            vec![update(
                1,
                620,
                &["a", "b", "c"],
                Measured::RoundAmounts { count: 3 }
            )]
        )]
    );
}

/// Three round payments to D on day 2.
fn three_thousands_on_day_2() -> Vec<Value> {
    vec![
        into_d("a", 2, 600, "x1", 1000.0),
        into_d("b", 2, 610, "x1", 2000.0),
        into_d("c", 2, 620, "x1", 3000.0),
    ]
}

fn opened_on_day_2() -> AlertUpdate {
    let measured = Measured::RoundAmounts { count: 3 };
    update(2, 620, &["a", "b", "c"], measured)
}

#[test]
fn payments_from_before_never_open_a_second_alert() {
    // Days 3 and 4 still look back to day 2's three thousands. Day 3 is quiet and day 4's £1,500
    // isn't round, so neither adds anything.
    let mut txns = three_thousands_on_day_2();
    txns.push(into_d("m", 4, 600, "x1", 1500.0));
    assert_eq!(
        raised(AlertRule::RoundAmounts, txns),
        vec![alert(
            "al_1",
            "D",
            AlertRule::RoundAmounts,
            vec![opened_on_day_2()]
        )]
    );
}

#[test]
fn an_alert_still_breaching_after_a_quiet_day_is_updated() {
    // Day 3 is quiet, but still breaches on day 2's payments, so day 4's thousand updates al_1.
    let mut txns = three_thousands_on_day_2();
    txns.push(into_d("d", 4, 600, "x1", 4000.0));
    let day_4 = update(4, 600, &["d"], Measured::RoundAmounts { count: 4 });
    assert_eq!(
        raised(AlertRule::RoundAmounts, txns),
        vec![alert(
            "al_1",
            "D",
            AlertRule::RoundAmounts,
            vec![opened_on_day_2(), day_4]
        )]
    );
}

#[test]
fn round_amounts_look_back_3_days() {
    let alerts = raised(
        AlertRule::RoundAmounts,
        vec![
            into_d("a", 1, 600, "x1", 1000.0),
            into_d("b", 2, 600, "x1", 1000.0),
            into_d("c", 4, 600, "x1", 1000.0),
        ],
    );
    assert_eq!(alerts, vec![]);
}

// ── Foreign activity ────────────────────────────────────────────────────────────────────────

fn aud(id: &str, day: Day, minute: Minute, aud: f64) -> Value {
    pay_in(id, (day, minute), "acc_d1", "acc_x_tours", aud, "AUD")
}

#[test]
fn a_days_foreign_volume_at_3_times_the_previous_average_and_10000_dollars_fires() {
    // Day 1: A$5,000 = $3,500. Day 2: A$15,000 = $10,500, exactly 3×, with £8,000 in that isn't
    // foreign. A$14,999.99 is just under.
    let day_2 = |aud_out| {
        vec![
            aud("a", 1, 600, 5000.0),
            into_d("h", 2, 500, "x1", 8000.0),
            aud("b", 2, 600, aud_out),
        ]
    };
    assert_eq!(raised(AlertRule::ForeignActivity, day_2(14_999.99)), vec![]);
    assert_eq!(
        raised(AlertRule::ForeignActivity, day_2(15_000.0)),
        vec![alert(
            "al_1",
            "D",
            AlertRule::ForeignActivity,
            vec![update(
                2,
                600,
                &["b"],
                Measured::ForeignActivity {
                    foreign_usd: 10_500.0,
                    previous_average_usd: 3_500.0
                }
            )]
        )]
    );
}

#[test]
fn a_first_foreign_day_of_10000_dollars_fires() {
    // Nothing foreign on day 1; A$14,285.72 = $10,000.004 on day 2.
    let alerts = raised(
        AlertRule::ForeignActivity,
        vec![
            into_d("h", 1, 600, "x1", 100.0),
            aud("b", 2, 600, 14_285.72),
        ],
    );
    assert_eq!(alerts.len(), 1);
    let Measured::ForeignActivity {
        previous_average_usd,
        ..
    } = alerts[0].updates[0].measured
    else {
        panic!("a foreign activity measurement");
    };
    assert_eq!(previous_average_usd.to_bits(), 0.0_f64.to_bits());
}

#[test]
fn a_payment_received_in_a_foreign_currency_is_foreign() {
    // D pays £8,000 that the tour operator receives as A$14,285.72: foreign, though D paid in
    // pounds. $10,000 on day 2, nothing before.
    let mut paid = out_of_d("b", 2, 600, "acc_x_tours", 8000.0);
    paid["amount_received"] = json!(14_285.72);
    paid["currency_received"] = json!("AUD");
    let alerts = raised(
        AlertRule::ForeignActivity,
        vec![into_d("h", 1, 600, "x1", 100.0), paid],
    );
    assert_eq!(alerts.len(), 1);
}
