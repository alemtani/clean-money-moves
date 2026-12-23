//! What the bank can see on the fixture: released transactions, counterparties and facts.
//! Expected values are from `fixtures/scenarios/fixture/EXPECTED.md` ("Released transactions",
//! "Daily totals (£)", "First appearance of each counterparty, per client", "External
//! counterparties in the view"), worked out by hand. Day 5 is *k*: debrief only.

mod common;

use common::fixture;
use game::view::{ClientDaily, CounterpartyView, DayInfo, FirstSeen};
use game::{released, visible};
use proptest::prelude::*;
use scenario::money::approx_eq;
use scenario::{AccountId, ClientId, Currency, Day, Scenario, TxnId, Weekday};

/// Every transaction in release order, from EXPECTED.md ("Released transactions"): `t01` to
/// `t37` with D's school trip, `t38` to `t41`, in their places by time.
const RELEASE: [&str; 41] = [
    "t01", "t02", "t03", "t04", "t05", "t06", "t07", // day 1
    "t08", "t09", "t10", "t11", "t12", "t13", "t14", "t15", "t16", "t17", "t18", // day 2
    "t19", "t20", "t21", "t22", "t23", "t38", "t24", "t25", "t26", "t39", "t27",
    "t28", // day 3
    "t29", "t30", "t31", "t32", "t40", "t33", "t41", "t34", "t35", // day 4
    "t36", "t37", // day 5
];

/// The first `count` transactions released.
fn first(count: usize) -> Vec<TxnId> {
    RELEASE[..count].iter().map(|id| TxnId::new(*id)).collect()
}

fn released_ids(scenario: &Scenario, day: Day) -> Vec<TxnId> {
    released(scenario, day).into_iter().map(|t| t.id).collect()
}

// ── Released transactions ───────────────────────────────────────────────────────────────────

#[test]
fn through_day_1_the_release_is_7_transactions() {
    assert_eq!(released_ids(fixture(), 1), first(7));
}

#[test]
fn through_day_2_the_release_is_18_transactions() {
    assert_eq!(released_ids(fixture(), 2), first(18));
}

#[test]
fn through_day_3_the_release_is_30_transactions() {
    assert_eq!(released_ids(fixture(), 3), first(30));
}

#[test]
fn through_day_4_the_release_is_39_transactions() {
    assert_eq!(released_ids(fixture(), 4), first(39));
}

#[test]
fn through_day_5_the_release_is_41_transactions() {
    assert_eq!(released_ids(fixture(), 5), first(41));
}

#[test]
fn the_visible_transactions_are_the_release() {
    let ids: Vec<TxnId> = visible(fixture(), 2)
        .transactions
        .into_iter()
        .map(|t| t.id)
        .collect();
    assert_eq!(ids, first(18));
}

#[test]
fn a_released_transaction_keeps_its_columns_and_gets_home_currency_equivalents() {
    // t21: E converts £1,800 into €2,000 within its own account. Pounds are home; €2,000 at 1.1 / 1.25 is £1,760.
    let txns = released(fixture(), 3);
    let t21 = txns.iter().find(|t| t.id.as_str() == "t21").expect("t21");
    assert_eq!((t21.day, t21.minute), (3, 540));
    assert_eq!((t21.from.as_str(), t21.to.as_str()), ("acc_e1", "acc_e1"));
    assert!(approx_eq(t21.amount_paid, 1800.0));
    assert!(approx_eq(t21.amount_received, 2000.0));
    assert!(approx_eq(t21.home_paid, 1800.0), "{}", t21.home_paid);
    assert!(
        approx_eq(t21.home_received, 1760.0),
        "{}",
        t21.home_received
    );
}

#[test]
fn a_foreign_currency_transaction_is_converted_at_its_own_rate() {
    // t02: D pays A$1,000, £560 at 0.7 / 1.25.
    let txns = released(fixture(), 1);
    let t02 = txns.iter().find(|t| t.id.as_str() == "t02").expect("t02");
    assert!(approx_eq(t02.home_paid, 560.0), "{}", t02.home_paid);
    assert!(approx_eq(t02.home_received, 560.0), "{}", t02.home_received);
}

#[test]
fn amounts_convert_to_the_scenarios_own_home_currency() {
    // The same bank with euros as home: t02's A$1,000 is $700, €636.36, and t01's £1,000, all A
    // paid out on day 1, is $1,250, €1,136.36.
    let mut scenario = fixture().clone();
    scenario.case.home_currency = Currency::EUR;
    let day_1 = visible(&scenario, 1);
    let t02 = day_1.transactions.iter().find(|t| t.id.as_str() == "t02");
    let paid = t02.expect("t02").home_paid;
    assert!((paid - 636.36).abs() < 0.01, "{paid}");
    let a = &day_1.facts.daily[0].days[0];
    assert!((a.money_out_home - 1136.36).abs() < 0.01, "{a:?}");
}

/// The fixture with its transactions in the given order.
/// The fixture loaded from a file with its transactions in the given order, so it goes through
/// the loader as a real scenario file does.
fn reordered(order: &[usize]) -> Scenario {
    let mut value = serde_json::to_value(fixture()).expect("the fixture serializes");
    let txns = value["transactions"]
        .as_array()
        .expect("transactions")
        .clone();
    value["transactions"] = order.iter().map(|&i| txns[i].clone()).collect();
    scenario::from_json(&value.to_string()).expect("the reordered fixture loads")
}

fn any_order() -> impl Strategy<Value = Vec<usize>> {
    Just((0..fixture().transactions.len()).collect::<Vec<_>>()).prop_shuffle()
}

/// `released` relies on the loader's sort. A scenario edited in memory skips it, so debug
/// builds (and so the tests) refuse it rather than release the wrong transactions.
#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "must have come through the loader")]
fn releasing_from_a_scenario_that_skipped_the_loader_panics_in_debug_builds() {
    let mut scenario = fixture().clone();
    scenario.transactions.reverse();
    released(&scenario, 1);
}

proptest! {
    /// The file's order doesn't matter: the release is in (day, minute, ID) order. `t25` and
    /// `t26` are both at 12:00 on day 3, `t23` and `t38` both at 10:00; the ID breaks the tie.
    #[test]
    fn the_release_is_in_day_minute_id_order_whatever_the_file_order(order in any_order()) {
        let scenario = reordered(&order);
        prop_assert_eq!(released_ids(&scenario, 3), first(30));
    }

    #[test]
    fn the_release_through_day_d_is_a_prefix_of_day_d_plus_1(
        order in any_order(),
        day in 1..5u8,
    ) {
        let scenario = reordered(&order);
        let today = released(&scenario, day);
        let tomorrow = released(&scenario, day + 1);
        prop_assert!(today.len() < tomorrow.len());
        prop_assert_eq!(&tomorrow[..today.len()], &today[..]);
    }
}

// ── Days ────────────────────────────────────────────────────────────────────────────────────

#[test]
fn the_days_run_from_1_to_the_current_day_with_their_weekday() {
    let expected = vec![
        DayInfo {
            day: 1,
            weekday: Weekday::Thursday,
        },
        DayInfo {
            day: 2,
            weekday: Weekday::Friday,
        },
        DayInfo {
            day: 3,
            weekday: Weekday::Saturday,
        },
    ];
    assert_eq!(visible(fixture(), 3).facts.days, expected);
}

#[test]
fn the_weekday_wraps_after_sunday() {
    let mut scenario = fixture().clone();
    scenario.case.day1_weekday = Weekday::Saturday;
    let weekdays: Vec<Weekday> = visible(&scenario, 4)
        .facts
        .days
        .iter()
        .map(|d| d.weekday)
        .collect();
    assert_eq!(
        weekdays,
        [
            Weekday::Saturday,
            Weekday::Sunday,
            Weekday::Monday,
            Weekday::Tuesday
        ]
    );
}

// ── Daily totals (£) ──────────────────────────────────────────────────────────────────────

/// (client, day, money in, money out), from EXPECTED.md.
const DAILY: [(&str, Day, f64, f64); 25] = [
    ("A", 1, 100.0, 1_000.0),
    ("A", 2, 100.0, 1_000.0),
    ("A", 3, 120.0, 1_000.0),
    ("A", 4, 100.0, 1_000.0),
    ("A", 5, 0.0, 1_000.0),
    ("B", 1, 2_000.0, 0.0),
    ("B", 2, 0.0, 0.0),
    ("B", 3, 0.0, 820.0),
    ("B", 4, 0.0, 0.0),
    ("B", 5, 0.0, 0.0),
    ("C", 1, 0.0, 0.0),
    ("C", 2, 2_000.0, 0.0),
    ("C", 3, 0.0, 0.0),
    ("C", 4, 0.0, 0.0),
    ("C", 5, 0.0, 0.0),
    ("D", 1, 500.0, 560.0),
    ("D", 2, 500.0, 560.0),
    ("D", 3, 8_500.0, 7_280.0),
    ("D", 4, 8_500.0, 7_280.0),
    ("D", 5, 0.0, 0.0),
    ("E", 1, 950.0, 0.0),
    ("E", 2, 1_950.0, 0.0),
    ("E", 3, 50.0, 1_760.0),
    ("E", 4, 50.0, 1_200.0),
    ("E", 5, 0.0, 1_000.0),
];

/// Checks `daily` against every DAILY row up to `through`, and that it holds nothing more.
fn assert_daily_matches(daily: &[ClientDaily], through: Day) {
    let clients: Vec<&str> = daily.iter().map(|c| c.client.as_str()).collect();
    assert_eq!(clients, ["A", "B", "C", "D", "E"], "through day {through}");
    for client in daily {
        let days: Vec<Day> = client.days.iter().map(|d| d.day).collect();
        assert_eq!(
            days,
            (1..=through).collect::<Vec<_>>(),
            "client {}",
            client.client
        );
    }
    for (client, day, money_in, money_out) in DAILY.into_iter().filter(|r| r.1 <= through) {
        let entry = daily
            .iter()
            .find(|c| c.client.as_str() == client)
            .and_then(|c| c.days.iter().find(|d| d.day == day))
            .expect("an entry for every client and day");
        let got = (entry.money_in_home, entry.money_out_home);
        assert!(
            approx_eq(got.0, money_in) && approx_eq(got.1, money_out),
            "{client} day {day} through day {through}: got {got:?}, expected {:?}",
            (money_in, money_out)
        );
    }
}

#[test]
fn daily_totals_through_day_1() {
    assert_daily_matches(&visible(fixture(), 1).facts.daily, 1);
}

#[test]
fn daily_totals_through_day_2() {
    assert_daily_matches(&visible(fixture(), 2).facts.daily, 2);
}

#[test]
fn daily_totals_through_day_3() {
    assert_daily_matches(&visible(fixture(), 3).facts.daily, 3);
}

#[test]
fn daily_totals_through_day_4() {
    assert_daily_matches(&visible(fixture(), 4).facts.daily, 4);
}

#[test]
fn daily_totals_through_day_5() {
    assert_daily_matches(&visible(fixture(), 5).facts.daily, 5);
}

// ── First appearance of each counterparty, per client ───────────────────────────────────────

/// (client, counterparty, first day), from EXPECTED.md, per client in order of first appearance.
const FIRST_SEEN: [(&str, &str, Day); 20] = [
    ("A", "acc_x_flour", 1),
    ("A", "acc_x_cards", 1),
    ("A", "acc_b1", 3),
    ("B", "acc_x_employer", 1),
    ("B", "acc_x_landlord", 3),
    ("B", "acc_a1", 3),
    ("C", "acc_x_b1", 2),
    ("C", "acc_x_b2", 2),
    ("C", "acc_x_b3", 2),
    ("C", "acc_x_b4", 2),
    ("D", "acc_x_tours", 1),
    ("D", "acc_x_holcards", 1),
    ("D", "acc_x_school", 3),
    ("E", "acc_x_booking", 1),
    ("E", "acc_x_s1", 1),
    ("E", "acc_x_s2", 2),
    ("E", "acc_x_s3", 2),
    ("E", "acc_x_r1", 3),
    ("E", "acc_x_r2", 4),
    ("E", "acc_x_r3", 5),
];

fn expected_first_seen(through: Day) -> Vec<FirstSeen> {
    FIRST_SEEN
        .into_iter()
        .filter(|row| row.2 <= through)
        .map(|(client, counterparty, day)| FirstSeen {
            client: ClientId::new(client),
            counterparty: AccountId::new(counterparty),
            day,
        })
        .collect()
}

#[test]
fn first_appearances_through_day_1() {
    assert_eq!(
        visible(fixture(), 1).facts.first_seen,
        expected_first_seen(1)
    );
}

#[test]
fn first_appearances_through_day_2() {
    assert_eq!(
        visible(fixture(), 2).facts.first_seen,
        expected_first_seen(2)
    );
}

#[test]
fn first_appearances_through_day_3() {
    assert_eq!(
        visible(fixture(), 3).facts.first_seen,
        expected_first_seen(3)
    );
}

#[test]
fn first_appearances_through_day_4() {
    assert_eq!(
        visible(fixture(), 4).facts.first_seen,
        expected_first_seen(4)
    );
}

#[test]
fn first_appearances_through_day_5() {
    assert_eq!(
        visible(fixture(), 5).facts.first_seen,
        expected_first_seen(5)
    );
}

// ── External counterparties in the view ─────────────────────────────────────────────────────

/// External accounts in order of first appearance, from EXPECTED.md.
const EXTERNAL: [(&str, Day); 18] = [
    ("acc_x_flour", 1),
    ("acc_x_tours", 1),
    ("acc_x_employer", 1),
    ("acc_x_booking", 1),
    ("acc_x_s1", 1),
    ("acc_x_holcards", 1),
    ("acc_x_cards", 1),
    ("acc_x_b1", 2),
    ("acc_x_b2", 2),
    ("acc_x_b3", 2),
    ("acc_x_b4", 2),
    ("acc_x_s2", 2),
    ("acc_x_s3", 2),
    ("acc_x_r1", 3),
    ("acc_x_landlord", 3),
    ("acc_x_school", 3),
    ("acc_x_r2", 4),
    ("acc_x_r3", 5),
];

fn expected_counterparties(through: Day) -> Vec<&'static str> {
    EXTERNAL
        .iter()
        .filter(|row| row.1 <= through)
        .map(|row| row.0)
        .collect()
}

fn got_counterparties(through: Day) -> Vec<String> {
    visible(fixture(), through)
        .counterparties
        .into_iter()
        .map(|c| c.account.0)
        .collect()
}

#[test]
fn through_day_1_there_are_7_external_counterparties() {
    assert_eq!(got_counterparties(1), expected_counterparties(1));
    assert_eq!(expected_counterparties(1).len(), 7);
}

#[test]
fn through_day_2_there_are_13_external_counterparties() {
    assert_eq!(got_counterparties(2), expected_counterparties(2));
    assert_eq!(expected_counterparties(2).len(), 13);
}

#[test]
fn through_day_3_there_are_16_external_counterparties() {
    assert_eq!(got_counterparties(3), expected_counterparties(3));
    assert_eq!(expected_counterparties(3).len(), 16);
}

#[test]
fn through_day_4_there_are_17_external_counterparties() {
    assert_eq!(got_counterparties(4), expected_counterparties(4));
    assert_eq!(expected_counterparties(4).len(), 17);
}

#[test]
fn through_day_5_there_are_18_external_counterparties() {
    assert_eq!(got_counterparties(5), expected_counterparties(5));
    assert_eq!(expected_counterparties(5).len(), 18);
}

#[test]
fn a_counterparty_at_the_players_own_bank_shows_its_name_number_and_bank() {
    let expected = CounterpartyView {
        account: AccountId::new("acc_x_landlord"),
        name: "Lettings Test Ltd".into(),
        number: "10-00-01 41000099".into(),
        bank_name: "Fixture Bank".into(),
    };
    assert!(visible(fixture(), 3).counterparties.contains(&expected));
}

#[test]
fn a_counterparty_at_another_bank_shows_that_bank() {
    let expected = CounterpartyView {
        account: AccountId::new("acc_x_r1"),
        name: "Rhein Fahrzeuge Test GmbH".into(),
        number: "DE00 1000 0000 0000 0001 01".into(),
        bank_name: "Rhine Test Bank".into(),
    };
    assert!(visible(fixture(), 3).counterparties.contains(&expected));
}

#[test]
fn the_hidden_hop_never_appears() {
    for day in 1..=5 {
        let ids = got_counterparties(day);
        assert!(!ids.iter().any(|id| id == "acc_h_u1"), "day {day}");
    }
    let json = serde_json::to_string(&visible(fixture(), 5).facts).expect("facts serialize");
    assert!(!json.contains("acc_h_u1"));
}
