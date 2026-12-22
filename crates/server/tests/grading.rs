//! Grading the reasons on demand (DESIGN.md §6.7): opening an ended game's debrief starts one
//! Jev request per graded decision, against a stub of the Decisions API. Expected scores are
//! from `fixtures/scenarios/fixture/EXPECTED.md` ("Scoring": *k* = 5, N = 3, max = 30, the
//! launderer is E) and PRD §3.6's worked example, by hand.

mod common;

use std::time::Duration;

use common::jev::{ANSWERED_BY, JevStub};
use common::{Options, TestServer, status_and_json};
use serde_json::{Value, json};

const GIVE_UP: &str = r#"{"type":"give_up"}"#;
const SAR_E: &str = r#"{"type":"end_day","decisions":[{"client":"E","decision":"sar","reason":"strangers pay in once"}]}"#;

/// PRD §3.6's worked example: B closed on day 2; C closed and a wrong SAR on D on day 3; E
/// caught on day 4.
const WORKED_EXAMPLE: [&str; 3] = [
    r#"{"type":"end_day","decisions":[{"client":"B","decision":"close","reason":"wages in, rent out"}]}"#,
    r#"{"type":"end_day","decisions":[{"client":"C","decision":"close","reason":"renewals"},{"client":"D","decision":"sar","reason":"trip money"}]}"#,
    r#"{"type":"end_day","decisions":[{"client":"E","decision":"sar","reason":"strangers pay in once"}]}"#,
];

/// A server grading through `jev`, and the token of a player whose game `g-1` played `actions`.
async fn ended_game(jev: &JevStub, actions: &[&str]) -> (TestServer, String) {
    let s = TestServer::start_with(Options::with_jev(jev.url())).await;
    let token = s.player_with_seeded_game(actions).await;
    (s, token)
}

async fn grading(s: &TestServer, token: &str) -> Value {
    let response = s
        .get_as("/api/v1/games/g-1/debrief", token)
        .send()
        .await
        .unwrap();
    let (status, body) = status_and_json(response).await;
    assert_eq!(status, 200);
    body["grading"].clone()
}

/// Open the debrief until grading is no longer pending, as the app polls.
async fn settled(s: &TestServer, token: &str) -> Value {
    for _ in 0..200 {
        let grading = grading(s, token).await;
        if grading["status"] != "pending" {
            return grading;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("grading is still pending");
}

fn open(client: &str) -> Value {
    json!({ "client": client, "rule": "open_innocent", "points": 3.0 })
}

/// Caught on day 2, E's reason graded `credit`: A–D open, 3 each; E: 2N × p = 6p.
fn caught_on_day_2(credit: f64, earned: f64, total: u32) -> Value {
    json!({
        "decision_days": 3,
        "clients": [
            open("A"), open("B"), open("C"), open("D"),
            { "client": "E", "rule": "caught", "day": 2, "credit": credit, "points": 6.0 * credit },
        ],
        "earned": earned,
        "max": 30.0,
        "total": total,
    })
}

#[tokio::test]
async fn opening_the_debrief_grades_the_catch_and_stores_the_score() {
    let jev = JevStub::start().await;
    let (s, token) = ended_game(&jev, &[SAR_E]).await;
    assert_eq!(grading(&s, &token).await, json!({ "status": "pending" }));
    // 500 + ⌊99 × 18 ÷ 30⌋ = 559.
    assert_eq!(
        settled(&s, &token).await,
        json!({ "status": "ready", "score": caught_on_day_2(1.0, 18.0, 559) })
    );
    // The request is DESIGN.md §6.7's, for E's SAR, with E's criteria from v1.json.
    let requests = jev.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0]["model"], "typesafe/jev-1.14-20261014");
    assert_eq!(requests[0]["state"]["client"], "Fixture School of Motoring");
    assert_eq!(requests[0]["state"]["decision"], "sar");
    assert_eq!(
        requests[0]["state"]["player_reason"],
        "strangers pay in once"
    );
}

#[tokio::test]
async fn the_worked_example_grades_three_reasons_and_scores_163() {
    let jev = JevStub::start().await;
    jev.credit("renewals", 0.2);
    let (s, token) = ended_game(&jev, &WORKED_EXAMPLE).await;
    let ready = settled(&s, &token).await;
    // D's SAR is on an innocent client: 0 whatever its reason, so it isn't sent.
    assert_eq!(
        jev.reasons(),
        ["renewals", "strangers pay in once", "wages in, rent out"]
    );
    // B: 3 + 3 × (1 + 1) ÷ 2 = 6; C: 3 + 2 × (1 + 0.2) ÷ 2 = 4.2; D: 0; E: 6; A open: 3.
    // 100 + ⌊99 × 19.2 ÷ 30⌋ = 163.
    assert_eq!(ready["status"], "ready");
    assert_eq!(ready["score"]["total"], 163);
    let points: Vec<f64> = ready["score"]["clients"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["points"].as_f64().unwrap())
        .collect();
    let expected = [3.0, 6.0, 4.2, 0.0, 6.0];
    assert!(
        points
            .iter()
            .zip(expected)
            .all(|(p, e)| (p - e).abs() < 1e-9),
        "{points:?}"
    );
}

#[tokio::test]
async fn the_requests_of_a_round_are_sent_together() {
    let jev = JevStub::start().await;
    jev.hold();
    let (s, token) = ended_game(&jev, &WORKED_EXAMPLE).await;
    assert_eq!(grading(&s, &token).await["status"], "pending");
    // All three arrive while the first is still unanswered.
    for _ in 0..200 {
        if jev.requests().len() == 3 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(jev.requests().len(), 3);
    jev.release();
    assert_eq!(settled(&s, &token).await["status"], "ready");
}

#[tokio::test]
async fn a_game_with_nothing_to_grade_gets_its_score_at_once_without_a_request() {
    let jev = JevStub::start().await;
    let (s, token) = ended_game(&jev, &[GIVE_UP]).await;
    // Gave up on day 2: A–D open, 12. ⌊99 × 12 ÷ 30⌋ = 39.
    assert_eq!(
        grading(&s, &token).await,
        json!({
            "status": "not_needed",
            "score": {
                "decision_days": 3,
                "clients": [
                    open("A"), open("B"), open("C"), open("D"),
                    { "client": "E", "rule": "launderer_open", "points": 0.0 },
                ],
                "earned": 12.0,
                "max": 30.0,
                "total": 39,
            }
        })
    );
    assert!(jev.requests().is_empty());
}

#[tokio::test]
async fn a_score_with_nothing_to_grade_is_stored_and_served_again() {
    let jev = JevStub::start().await;
    let (s, token) = ended_game(&jev, &[GIVE_UP]).await;
    let first = grading(&s, &token).await;
    let (status, score): (String, String) = s
        .db()
        .query_row(
            "SELECT status, score FROM debriefs WHERE game_id = 'g-1'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(status, "not_needed");
    assert_eq!(
        serde_json::from_str::<Value>(&score).unwrap(),
        first["score"]
    );
    assert_eq!(grading(&s, &token).await, first);
}

#[tokio::test]
async fn opening_the_debrief_again_while_grading_never_sends_a_second_round() {
    let jev = JevStub::start().await;
    jev.hold();
    let (s, token) = ended_game(&jev, &[SAR_E]).await;
    for _ in 0..3 {
        assert_eq!(grading(&s, &token).await, json!({ "status": "pending" }));
    }
    jev.release();
    assert_eq!(settled(&s, &token).await["status"], "ready");
    for _ in 0..3 {
        assert_eq!(grading(&s, &token).await["status"], "ready");
    }
    assert_eq!(jev.requests().len(), 1);
}

#[tokio::test]
async fn a_stored_score_never_changes_even_after_a_restart() {
    let jev = JevStub::start().await;
    jev.credit("strangers pay in once", 0.5);
    let (s, token) = ended_game(&jev, &[SAR_E]).await;
    // E: 6 × 0.5 = 3. 500 + ⌊99 × 15 ÷ 30⌋ = 549.
    let stored = json!({ "status": "ready", "score": caught_on_day_2(0.5, 15.0, 549) });
    assert_eq!(settled(&s, &token).await, stored);
    jev.credit("strangers pay in once", 1.0);
    s.clock().advance(3_600_000);
    let s = s.restart().await;
    assert_eq!(grading(&s, &token).await, stored);
    assert_eq!(jev.requests().len(), 1);
}

#[tokio::test]
async fn a_failed_round_runs_again_when_the_debrief_is_opened_a_minute_later() {
    let jev = JevStub::start().await;
    jev.fail(true);
    let (s, token) = ended_game(&jev, &[SAR_E]).await;
    assert_eq!(settled(&s, &token).await, json!({ "status": "failed" }));
    assert_eq!(jev.requests().len(), 1);

    // Within the minute, it stays failed: the app's polling never calls Jev again.
    s.clock().advance(59_999);
    assert_eq!(grading(&s, &token).await, json!({ "status": "failed" }));
    assert_eq!(jev.requests().len(), 1);

    jev.fail(false);
    s.clock().advance(1);
    assert_eq!(grading(&s, &token).await, json!({ "status": "pending" }));
    assert_eq!(
        settled(&s, &token).await,
        json!({ "status": "ready", "score": caught_on_day_2(1.0, 18.0, 559) })
    );
    assert_eq!(jev.requests().len(), 2);
}

#[tokio::test]
async fn one_failed_request_fails_the_round_and_stores_no_score() {
    let jev = JevStub::start().await;
    jev.credit("renewals", 1.5); // outside 0–1: Jev's answer is refused
    let (s, token) = ended_game(&jev, &WORKED_EXAMPLE).await;
    assert_eq!(settled(&s, &token).await, json!({ "status": "failed" }));
    let stored: Option<String> = s
        .db()
        .query_row(
            "SELECT score FROM debriefs WHERE game_id = 'g-1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(stored, None);
}

#[tokio::test]
async fn without_an_api_key_grading_fails_without_a_request() {
    let s = TestServer::start().await;
    let token = s.player_with_seeded_game(&[SAR_E]).await;
    assert_eq!(settled(&s, &token).await, json!({ "status": "failed" }));
}

#[tokio::test]
async fn a_round_a_restart_cut_off_runs_again_when_the_debrief_is_opened() {
    let jev = JevStub::start().await;
    jev.hold();
    let (s, token) = ended_game(&jev, &[SAR_E]).await;
    assert_eq!(grading(&s, &token).await["status"], "pending");
    let s = s.restart().await;
    assert_eq!(grading(&s, &token).await["status"], "pending");
    jev.release();
    assert_eq!(settled(&s, &token).await["status"], "ready");
    assert_eq!(jev.requests().len(), 2);
}

/// The stored total, a plain integer column, so scores can be sorted and indexed.
fn stored_total(s: &TestServer) -> Option<i64> {
    s.db()
        .query_row(
            "SELECT total FROM debriefs WHERE game_id = 'g-1'",
            [],
            |r| r.get(0),
        )
        .unwrap()
}

#[tokio::test]
async fn the_total_is_stored_as_an_integer_with_the_score() {
    let jev = JevStub::start().await;
    jev.hold();
    let (s, token) = ended_game(&jev, &[SAR_E]).await;
    grading(&s, &token).await;
    assert_eq!(stored_total(&s), None);
    jev.release();
    settled(&s, &token).await;
    // 500 + ⌊99 × 18 ÷ 30⌋ = 559.
    assert_eq!(stored_total(&s), Some(559));
}

#[tokio::test]
async fn a_total_with_nothing_to_grade_is_stored_at_once() {
    let jev = JevStub::start().await;
    let (s, token) = ended_game(&jev, &[GIVE_UP]).await;
    grading(&s, &token).await;
    // ⌊99 × 12 ÷ 30⌋ = 39.
    assert_eq!(stored_total(&s), Some(39));
}

#[tokio::test]
async fn each_credit_is_stored_with_the_snapshot_that_gave_it() {
    let jev = JevStub::start().await;
    let (s, token) = ended_game(&jev, &[SAR_E]).await;
    settled(&s, &token).await;
    let credits: String = s
        .db()
        .query_row(
            "SELECT credits FROM debriefs WHERE game_id = 'g-1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&credits).unwrap(),
        json!([{ "client": "E", "credit": 1.0, "snapshot": ANSWERED_BY }])
    );
}
