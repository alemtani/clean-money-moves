//! The day a case opens on (PRD §3.2), against the hand-written fixture. E's laundering is t05 on
//! day 1, t15 and t16 on day 2, t21 and t22 on day 3, t29 and t30 on day 4, and t36 on day 5.

mod common;

use common::fixture_value;
use scenario::{Day, from_json};
use serde_json::json;

/// The fixture's opening day with only these transactions labelled laundering.
fn opening_day(laundering: &[&str]) -> Day {
    let mut v = fixture_value();
    v["answer"]["laundering_txns"] = json!(laundering);
    from_json(&v.to_string()).unwrap().opening_day()
}

#[test]
fn a_case_opens_on_the_first_laundering_day() {
    assert_eq!(opening_day(&["t21", "t22", "t29", "t30", "t36"]), 3);
    assert_eq!(opening_day(&["t29", "t30", "t36"]), 4);
}

#[test]
fn a_case_never_opens_before_day_2() {
    // Day 1 alone gives nothing to compare against.
    assert_eq!(opening_day(&["t05", "t21", "t36"]), 2);
    assert_eq!(opening_day(&["t15", "t36"]), 2);
}

#[test]
fn with_no_known_laundering_transaction_it_is_day_2() {
    // Lint reports the missing label; the day still has to be one.
    assert_eq!(opening_day(&["t99"]), 2);
}
