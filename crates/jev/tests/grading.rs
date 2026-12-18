//! Grading reasons and the reason-grading check against a stub Decisions API over real HTTP.

mod common;

use std::time::Duration;

use common::{FIXTURE, is_right_sample, noul_reply, stub, stub_with};
use jev::grading::{self, Decision, Graded};
use jev::reason_grading::{self, SampleKind};
use jev::{Client, Error};
use scenario::ClientId;

const MODEL: &str = "typesafe/jev-test";
const SNAPSHOT: &str = "typesafe/jev-test-20261001";

fn fixture() -> scenario::Scenario {
    scenario::from_json(FIXTURE).unwrap()
}

fn client(url: &str) -> Client {
    Client::new(url, "test-key", Duration::from_secs(5))
}

fn a_close(reason: &str) -> jev::Request<grading::State> {
    let s = fixture();
    let a = s.reasons(&ClientId::new("A")).unwrap().clone();
    grading::request(&s, &a, Decision::Close, reason, MODEL)
}

#[tokio::test]
async fn a_graded_reason_is_its_noul_with_the_snapshot_that_gave_it() {
    let s = stub(200, noul_reply(SNAPSHOT, 0.83), Duration::ZERO).await;
    let request = a_close("same flour mill daily");

    let got = grading::grade(&client(&s.url), &request).await;

    let expected = Graded {
        credit: 0.83,
        snapshot: SNAPSHOT.into(),
    };
    assert_eq!(got, Ok(expected));
    let sent = s.sent.lock().unwrap().clone();
    assert_eq!(sent.authorization.as_deref(), Some("Bearer test-key"));
    assert_eq!(sent.body, Some(serde_json::to_value(&request).unwrap()));
}

#[tokio::test]
async fn grading_fails_on_a_refusal_or_a_probability_outside_0_to_1() {
    let refusal = serde_json::json!({
        "model": SNAPSHOT, "answers": { "meets_criteria": { "type": "refusal" } }
    });
    let s = stub(200, refusal, Duration::ZERO).await;
    let got = grading::grade(&client(&s.url), &a_close("x")).await;
    assert_eq!(got, Err(Error::Refusal("meets_criteria".into())));

    let s = stub(200, noul_reply(SNAPSHOT, 1.5), Duration::ZERO).await;
    let got = grading::grade(&client(&s.url), &a_close("x")).await;
    assert_eq!(
        got,
        Err(Error::BadProbability {
            question: "meets_criteria".into(),
            probability: 1.5
        })
    );
}

/// A stub that grades the fixture's right samples `right` and every other one `other`.
async fn grader(right: f64, other: f64) -> common::Stub {
    stub_with(
        move |body| {
            let p = if is_right_sample(body) { right } else { other };
            (200, noul_reply(SNAPSHOT, p))
        },
        Duration::ZERO,
    )
    .await
}

#[tokio::test]
async fn the_check_sends_every_sample_as_the_game_would_and_passes_when_all_are_in_band() {
    let s = grader(0.9, 0.1).await;

    let result = reason_grading::run(&client(&s.url), &fixture(), MODEL)
        .await
        .unwrap();

    let requests = reason_grading::requests(&fixture(), MODEL);
    let mut sent: Vec<String> = s
        .bodies
        .lock()
        .unwrap()
        .iter()
        .map(|b| b.to_string())
        .collect();
    let mut expected: Vec<String> = requests
        .iter()
        .map(|r| serde_json::to_value(r).unwrap().to_string())
        .collect();
    sent.sort();
    expected.sort();
    assert_eq!(sent, expected);

    assert!(result.passed);
    assert_eq!(result.snapshot, SNAPSHOT);
    assert_eq!(
        result.request_sha256,
        reason_grading::requests_hash(&requests)
    );
    assert_eq!(result.graded.len(), 25);
    for g in &result.graded {
        let want = if g.sample.kind.is_right() { 0.9 } else { 0.1 };
        assert_eq!(g.credit, want, "{:?}", g.sample);
    }
    assert_eq!(reason_grading::verify(&fixture(), MODEL, &result), Ok(()));
}

// A credit between the bands fails the check, whichever side it misses.
#[tokio::test]
async fn a_sample_between_the_bands_fails_the_check() {
    for (right, other) in [(0.69, 0.1), (0.9, 0.31)] {
        let s = grader(right, other).await;
        let result = reason_grading::run(&client(&s.url), &fixture(), MODEL)
            .await
            .unwrap();
        assert!(!result.passed, "{right} {other}");
    }
}

#[tokio::test]
async fn one_failed_request_fails_the_run() {
    let s = stub_with(
        |body| {
            if body["state"]["player_reason"] == "seems ok" {
                (500, serde_json::json!({ "error": "no" }))
            } else {
                (200, noul_reply(SNAPSHOT, 0.5))
            }
        },
        Duration::ZERO,
    )
    .await;
    let got = reason_grading::run(&client(&s.url), &fixture(), MODEL).await;
    assert!(
        matches!(got, Err(Error::Http { status: 500, .. })),
        "{got:?}"
    );
}

#[test]
fn the_kinds_are_written_in_snake_case() {
    assert_eq!(
        serde_json::to_value(SampleKind::ShortRight).unwrap(),
        serde_json::json!("short_right")
    );
}
