//! When the laundering starts (PRD §3.3), against the hand-written fixture. E's laundering is t05 on
//! day 1, t15 and t16 on day 2, t21 and t22 on day 3, t29 and t30 on day 4, and t36 on day 5.

mod common;

use common::fixture_value;
use scenario::{ClientId, Scenario, from_json};
use serde_json::json;

/// The fixture with only these transactions labelled laundering.
fn fixture_laundering(txns: &[&str]) -> Scenario {
    let mut v = fixture_value();
    v["answer"]["laundering_txns"] = json!(txns);
    from_json(&v.to_string()).unwrap()
}

#[test]
fn it_starts_on_the_day_of_the_first_laundering_transaction() {
    let start = |txns: &[&str]| fixture_laundering(txns).laundering_starts();
    assert_eq!(start(&["t05", "t21", "t36"]), Some(1));
    assert_eq!(start(&["t29", "t21", "t36"]), Some(3));
}

#[test]
fn with_no_known_laundering_transaction_it_never_starts() {
    // Lint reports the missing label.
    let s = fixture_laundering(&["t99"]);
    assert_eq!(s.laundering_starts(), None);
    assert!(!s.is_laundering(&ClientId::new("E"), 4));
}

#[test]
fn only_the_launderer_is_laundering_and_only_from_that_day() {
    let s = fixture_laundering(&["t21", "t36"]);
    let e = ClientId::new("E");
    assert!(!s.is_laundering(&e, 2));
    assert!(s.is_laundering(&e, 3));
    assert!(s.is_laundering(&e, 4));
    assert!(!s.is_laundering(&ClientId::new("D"), 3));
}
