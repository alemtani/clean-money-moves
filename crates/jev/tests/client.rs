//! The equal-suspicion check against a stub Decisions API over real HTTP.

mod common;

use std::collections::BTreeMap;
use std::time::Duration;

use common::{FIXTURE, choice_reply, stub};
use jev::equal_suspicion::{self, CheckResult};
use jev::{Client, Error};

const MODEL: &str = "typesafe/jev-test";
const SNAPSHOT: &str = "typesafe/jev-test-20261001";

fn fixture() -> scenario::Scenario {
    scenario::from_json(FIXTURE).unwrap()
}

fn client(url: &str) -> Client {
    Client::new(url, "test-key", Duration::from_secs(5))
}

fn probabilities(p: [f64; 5]) -> BTreeMap<String, f64> {
    ["A", "B", "C", "D", "E"]
        .iter()
        .map(|k| (*k).to_owned())
        .zip(p)
        .collect()
}

#[tokio::test]
async fn an_even_answer_passes_and_records_the_snapshot_and_the_hash_of_what_was_sent() {
    let p = [0.2, 0.2, 0.2, 0.2, 0.2];
    let s = stub(200, choice_reply(SNAPSHOT, p), Duration::ZERO).await;

    let result = equal_suspicion::run(&client(&s.url), &fixture(), MODEL)
        .await
        .unwrap();

    let request = equal_suspicion::request(&fixture(), MODEL);
    let expected = CheckResult {
        snapshot: SNAPSHOT.into(),
        request_sha256: equal_suspicion::request_hash(&request),
        probabilities: probabilities(p),
        confidence: 0.0,
        passed: true,
    };
    assert_eq!(result, expected);
    let sent = s.sent.lock().unwrap().clone();
    assert_eq!(sent.authorization.as_deref(), Some("Bearer test-key"));
    assert_eq!(sent.body, Some(serde_json::to_value(&request).unwrap()));
}

// A top share of 0.9 over five: confidence (5 × 0.9 − 1) ÷ 4 = 0.875.
#[tokio::test]
async fn a_clear_favourite_fails() {
    let p = [0.025, 0.025, 0.025, 0.025, 0.9];
    let s = stub(200, choice_reply(SNAPSHOT, p), Duration::ZERO).await;
    let result = equal_suspicion::run(&client(&s.url), &fixture(), MODEL)
        .await
        .unwrap();
    assert!(!result.passed);
    assert!((result.confidence - 0.875).abs() < 1e-12);
}

// The boundary: 0.4 over five is a confidence of exactly 0.25, which fails.
#[tokio::test]
async fn a_confidence_of_exactly_one_quarter_fails() {
    let p = [0.15, 0.15, 0.15, 0.15, 0.4];
    let s = stub(200, choice_reply(SNAPSHOT, p), Duration::ZERO).await;
    let result = equal_suspicion::run(&client(&s.url), &fixture(), MODEL)
        .await
        .unwrap();
    assert_eq!((result.confidence, result.passed), (0.25, false));
}

// Two front-runners holding 0.6 together fail, though the top one alone (confidence 0.125)
// wouldn't.
#[tokio::test]
async fn two_front_runners_fail_together() {
    let p = [0.1, 0.1, 0.2, 0.3, 0.3];
    let s = stub(200, choice_reply(SNAPSHOT, p), Duration::ZERO).await;
    let result = equal_suspicion::run(&client(&s.url), &fixture(), MODEL)
        .await
        .unwrap();
    assert_eq!((result.confidence, result.passed), (0.125, false));
}

#[tokio::test]
async fn http_errors_fail_with_their_status_and_body() {
    for status in [401, 402, 429, 500, 502] {
        let body = serde_json::json!({ "error": { "code": status, "message": "no" } });
        let s = stub(status, body.clone(), Duration::ZERO).await;
        let got = equal_suspicion::run(&client(&s.url), &fixture(), MODEL).await;
        assert_eq!(
            got,
            Err(Error::Http {
                status,
                body: body.to_string()
            })
        );
    }
}

#[tokio::test]
async fn another_models_answer_fails() {
    let s = stub(
        200,
        choice_reply("typesafe/jev-9", [0.2; 5]),
        Duration::ZERO,
    )
    .await;
    let got = equal_suspicion::run(&client(&s.url), &fixture(), MODEL).await;
    assert_eq!(
        got,
        Err(Error::WrongModel {
            pinned: MODEL.into(),
            answered: "typesafe/jev-9".into()
        })
    );
}

#[tokio::test]
async fn a_refusal_fails() {
    let body =
        serde_json::json!({ "model": SNAPSHOT, "answers": { "launderer": { "type": "refusal" } } });
    let s = stub(200, body, Duration::ZERO).await;
    let got = equal_suspicion::run(&client(&s.url), &fixture(), MODEL).await;
    assert_eq!(got, Err(Error::Refusal("launderer".into())));
}

#[tokio::test]
async fn an_unreadable_answer_fails() {
    let s = stub(200, serde_json::json!({ "nothing": true }), Duration::ZERO).await;
    let got = equal_suspicion::run(&client(&s.url), &fixture(), MODEL).await;
    assert!(matches!(got, Err(Error::Parse(_))), "{got:?}");
}

#[tokio::test]
async fn a_hung_request_times_out() {
    let s = stub(
        200,
        choice_reply(SNAPSHOT, [0.2; 5]),
        Duration::from_secs(5),
    )
    .await;
    let quick = Client::new(&s.url, "k", Duration::from_millis(200));
    let got = equal_suspicion::run(&quick, &fixture(), MODEL).await;
    assert!(matches!(got, Err(Error::Transport(_))), "{got:?}");
}
