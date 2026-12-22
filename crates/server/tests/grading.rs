//! Grading the reasons (DESIGN.md §6.7): the action that ends a game starts one Jev request per
//! graded decision, and a background sweeper grades failed rounds again, against a stub of the
//! Decisions API. Expected scores are
//! from `fixtures/scenarios/fixture/EXPECTED.md` ("Scoring": *k* = 5, N = 3, max = 30, the
//! launderer is E) and PRD §3.6's worked example, by hand.

mod common;

use std::time::Duration;

use common::actions::{act, close, file_sar, give_up, key};
use common::jev::{ANSWERED_BY, JevStub};
use common::{Options, TestServer, seq_uuid, status_and_json};
use game::GameId;
use serde_json::{Value, json};
use server::auth::PlayerId;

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

/// A game that ended with no grading stored (before grading existed, or a start that was
/// missed) is graded when its debrief opens. The seeded games below are such games.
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
async fn the_worked_example_grades_three_reasons_and_scores_164() {
    let jev = JevStub::start().await;
    jev.credit("renewals", 0.45);
    let (s, token) = ended_game(&jev, &WORKED_EXAMPLE).await;
    let ready = settled(&s, &token).await;
    // D's SAR is on an innocent client: 0 whatever its reason, so it isn't sent.
    assert_eq!(
        jev.reasons(),
        ["renewals", "strangers pay in once", "wages in, rent out"]
    );
    // C's 0.45 earns a credit of 0.5. B: 3 + 3 × (1 + 1) ÷ 2 = 6; C: 3 + 2 × (1 + 0.5) ÷ 2 = 4.5;
    // D: 0; E: 6; A open: 3. 100 + ⌊99 × 19.5 ÷ 30⌋ = 164.
    assert_eq!(ready["status"], "ready");
    assert_eq!(ready["score"]["total"], 164);
    let points: Vec<f64> = ready["score"]["clients"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["points"].as_f64().unwrap())
        .collect();
    let expected = [3.0, 6.0, 4.5, 0.0, 6.0];
    assert!(
        points
            .iter()
            .zip(expected)
            .all(|(p, e)| (p - e).abs() < 1e-9),
        "{points:?}"
    );
}

/// Jev's probability is stored as it came; the score uses its band.
#[tokio::test]
async fn a_probability_scores_by_its_band_and_is_stored_as_it_came() {
    let jev = JevStub::start().await;
    jev.credit("strangers pay in once", 0.95);
    let (s, token) = ended_game(&jev, &[SAR_E]).await;
    // 0.95 earns full credit: 500 + ⌊99 × 18 ÷ 30⌋ = 559.
    assert_eq!(
        settled(&s, &token).await,
        json!({ "status": "ready", "score": caught_on_day_2(1.0, 18.0, 559) })
    );
    assert_eq!(
        stored_credits(&s),
        json!([{ "client": "E", "probability": 0.95, "snapshot": ANSWERED_BY }])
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
async fn opening_a_failed_debrief_never_grades_again() {
    let jev = JevStub::start().await;
    jev.fail(true);
    let (s, token) = ended_game(&jev, &[SAR_E]).await;
    assert_eq!(settled(&s, &token).await, json!({ "status": "failed" }));
    for _ in 0..3 {
        assert_eq!(grading(&s, &token).await, json!({ "status": "failed" }));
    }
    jev.wait_for(1).await;
}

#[tokio::test]
async fn the_sweeper_grades_a_failed_round_again_backing_off_until_it_succeeds() {
    let jev = JevStub::start().await;
    jev.fail(true);
    let (s, token) = ended_game(&jev, &[SAR_E]).await;
    assert_eq!(settled(&s, &token).await, json!({ "status": "failed" }));
    jev.wait_for(1).await;

    // The first retry comes 10 s after the failure, not before.
    s.clock().advance(9_999);
    jev.wait_for(1).await;
    s.clock().advance(1);
    jev.wait_for(2).await;
    assert_eq!(settled(&s, &token).await, json!({ "status": "failed" }));

    // The second waits 20 s.
    s.clock().advance(19_999);
    jev.wait_for(2).await;
    jev.fail(false);
    s.clock().advance(1);
    jev.wait_for(3).await;
    assert_eq!(
        settled(&s, &token).await,
        json!({ "status": "ready", "score": caught_on_day_2(1.0, 18.0, 559) })
    );
}

#[tokio::test]
async fn retries_back_off_to_at_most_five_minutes_apart() {
    let jev = JevStub::start().await;
    jev.fail(true);
    let (s, token) = ended_game(&jev, &[SAR_E]).await;
    settled(&s, &token).await;
    // Retries after 10, 20, 40, 80 and 160 s, then every 300 s.
    for (n, seconds) in [
        (2, 10),
        (3, 20),
        (4, 40),
        (5, 80),
        (6, 160),
        (7, 300),
        (8, 300),
    ] {
        s.clock().advance(seconds * 1000 - 1);
        jev.wait_for(n - 1).await;
        s.clock().advance(1);
        jev.wait_for(n).await;
    }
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

/// A round's lease: twice the Jev timeout, which the harness sets to 5 s. A round still pending
/// after its lease is taken to have died with its worker.
const LEASE_MS: i64 = 10_000;

#[tokio::test]
async fn the_sweeper_takes_over_a_round_whose_lease_ran_out() {
    let jev = JevStub::start().await;
    jev.hold();
    let (s, token) = ended_game(&jev, &[SAR_E]).await;
    assert_eq!(grading(&s, &token).await["status"], "pending");
    jev.wait_for(1).await;
    s.clock().advance(LEASE_MS - 1);
    jev.wait_for(1).await;
    s.clock().advance(1);
    jev.wait_for(2).await;
    jev.release();
    assert_eq!(settled(&s, &token).await["status"], "ready");
}

#[tokio::test]
async fn a_restart_leaves_a_pending_round_alone_until_its_lease_runs_out() {
    let jev = JevStub::start().await;
    jev.hold();
    let (s, token) = ended_game(&jev, &[SAR_E]).await;
    assert_eq!(grading(&s, &token).await["status"], "pending");
    let s = s.restart().await;
    // Another worker may still be grading it: nothing is taken over at startup.
    assert_eq!(grading(&s, &token).await["status"], "pending");
    jev.wait_for(1).await;
    s.clock().advance(LEASE_MS);
    jev.wait_for(2).await;
    jev.release();
    assert_eq!(settled(&s, &token).await["status"], "ready");
}

#[tokio::test]
async fn only_the_latest_round_stores_its_result() {
    let jev = JevStub::start().await;
    let (s, _token) = ended_game(&jev, &[SAR_E]).await;
    let conn = s.db();
    let owned = server::db::owned_game(&conn, &PlayerId(seq_uuid(1)), &GameId::new("g-1"))
        .unwrap()
        .unwrap();
    let first = server::db::start_grading(&conn, &owned, 0).unwrap();
    let second = server::db::start_grading(&conn, &owned, 0).unwrap();
    assert_eq!((first, second), (1, 2));
    let score: game::view::Score = serde_json::from_value(caught_on_day_2(1.0, 18.0, 559)).unwrap();
    // The first round, taken over, answers late: neither its failure nor its score is stored.
    server::db::grading_failed(&conn, &owned, first, "late", 1).unwrap();
    server::db::grading_ready(&conn, &owned, first, "[]", &score, 1).unwrap();
    let status = |conn: &rusqlite::Connection| -> String {
        conn.query_row("SELECT status FROM debriefs", [], |r| r.get(0))
            .unwrap()
    };
    assert_eq!(status(&conn), "pending");
    server::db::grading_ready(&conn, &owned, second, "[]", &score, 2).unwrap();
    assert_eq!(status(&conn), "ready");
}

// ── Grading starts when the game ends ───────────────────────────────────────────────────────

/// A server grading through `jev`, a new player's token, and the ID of their new game.
async fn new_game(jev: &JevStub) -> (TestServer, String, String) {
    let s = TestServer::start_with(Options::with_jev(jev.url())).await;
    let token = s.new_player().await;
    let response = s
        .post("/api/v1/scenarios/fixture/games")
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    let (status, body) = status_and_json(response).await;
    assert_eq!(status, 201);
    let id = body["game_id"].as_str().unwrap().to_owned();
    (s, token, id)
}

#[tokio::test]
async fn the_action_that_ends_the_game_starts_grading_before_the_debrief_opens() {
    let jev = JevStub::start().await;
    let (s, token, id) = new_game(&jev).await;
    let ending = file_sar("E", "strangers pay in once");
    let response = act(&s, &token, &id, "\"v0\"", &key(1), &ending).await;
    assert_eq!(response.status(), 200);
    jev.wait_for(1).await;
    assert_eq!(jev.reasons(), ["strangers pay in once"]);
    let debrief = s
        .get_as(&format!("/api/v1/games/{id}/debrief"), &token)
        .send()
        .await
        .unwrap();
    let (_, body) = status_and_json(debrief).await;
    assert_eq!(
        body["grading"],
        json!({ "status": "ready", "score": caught_on_day_2(1.0, 18.0, 559) })
    );
    jev.wait_for(1).await;
}

/// The ending action and its grading row are stored together or not at all, so a server that
/// stops between the two can't leave an ended game that no sweeper will ever grade.
#[tokio::test]
async fn an_ending_action_is_never_stored_without_its_grading_row() {
    let jev = JevStub::start().await;
    let (s, token, id) = new_game(&jev).await;
    s.db()
        .execute_batch(
            "CREATE TRIGGER no_grading BEFORE INSERT ON debriefs \
             BEGIN SELECT RAISE(ABORT, 'no grading'); END;",
        )
        .unwrap();
    let ending = file_sar("E", "strangers pay in once");
    let response = act(&s, &token, &id, "\"v0\"", &key(1), &ending).await;
    assert_eq!(response.status(), 500);
    let actions: i64 = s
        .db()
        .query_row("SELECT COUNT(*) FROM actions", [], |r| r.get(0))
        .unwrap();
    assert_eq!(actions, 0);
    jev.wait_for(0).await;
}

#[tokio::test]
async fn a_day_that_doesnt_end_the_game_grades_nothing() {
    let jev = JevStub::start().await;
    let (s, token, id) = new_game(&jev).await;
    let day = close("A", "same flour mill daily");
    let response = act(&s, &token, &id, "\"v0\"", &key(1), &day).await;
    assert_eq!(response.status(), 200);
    jev.wait_for(0).await;
    let stored: i64 = s
        .db()
        .query_row("SELECT COUNT(*) FROM debriefs", [], |r| r.get(0))
        .unwrap();
    assert_eq!(stored, 0);
}

#[tokio::test]
async fn giving_up_stores_the_score_at_once_with_no_request() {
    let jev = JevStub::start().await;
    let (s, token, id) = new_game(&jev).await;
    let response = act(&s, &token, &id, "\"v0\"", &key(1), &give_up()).await;
    assert_eq!(response.status(), 200);
    let status: String = s
        .db()
        .query_row("SELECT status FROM debriefs", [], |r| r.get(0))
        .unwrap();
    assert_eq!(status, "not_needed");
    jev.wait_for(0).await;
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

/// The stored credits column: Jev's answers, as they came.
fn stored_credits(s: &TestServer) -> Value {
    let credits: String = s
        .db()
        .query_row(
            "SELECT credits FROM debriefs WHERE game_id = 'g-1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    serde_json::from_str(&credits).unwrap()
}

#[tokio::test]
async fn each_probability_is_stored_with_the_snapshot_that_gave_it() {
    let jev = JevStub::start().await;
    let (s, token) = ended_game(&jev, &[SAR_E]).await;
    settled(&s, &token).await;
    assert_eq!(
        stored_credits(&s),
        json!([{ "client": "E", "probability": 1.0, "snapshot": ANSWERED_BY }])
    );
}
