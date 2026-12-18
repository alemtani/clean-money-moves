//! The debrief (DESIGN.md §6.4, §6.7): `GET /api/v1/games/{id}/debrief`. `409` while the game
//! is playing, the deterministic debrief once it has ended, ownership `404`. What's in it is
//! checked in `crates/game/tests/debrief.rs`; here, that it's served whole. Expected values are
//! from `fixtures/scenarios/fixture/EXPECTED.md` ("Setup": the launderer is E; "The state machine
//! on the fixture") and the answer key and verdict lines in `v1.json`, read by hand.

mod common;

use common::{TestServer, error_body, status_and_json};
use reqwest::Response;
use serde_json::{Value, json};

const END_DAY: &str = r#"{"type":"end_day","decisions":[]}"#;
const GIVE_UP: &str = r#"{"type":"give_up"}"#;
const SAR_E: &str = r#"{"type":"end_day","decisions":[{"client":"E","decision":"sar","reason":"strangers pay in once"}]}"#;
const SAR_C: &str = r#"{"type":"end_day","decisions":[{"client":"C","decision":"sar","reason":"burst of new senders"}]}"#;
const SAR_A: &str =
    r#"{"type":"end_day","decisions":[{"client":"A","decision":"sar","reason":"cash"}]}"#;
const CLOSE_E: &str =
    r#"{"type":"end_day","decisions":[{"client":"E","decision":"close","reason":"quiet"}]}"#;

async fn debrief(s: &TestServer, token: &str, id: &str) -> Response {
    s.get_as(&format!("/api/v1/games/{id}/debrief"), token)
        .send()
        .await
        .unwrap()
}

/// A debrief SAR: the SAR's fields, and its decoy's note (`null` unless a wrong SAR on a decoy).
fn sar(index: u8, day: u8, client: &str, result: &str, reason: &str) -> Value {
    json!({
        "index": index, "day": day, "client": client, "result": result, "reason": reason,
        "decoy": null,
    })
}

fn with_note(mut sar: Value, misconception: &str, explanation: &str) -> Value {
    sar["decoy"] = json!({ "misconception": misconception, "explanation": explanation });
    sar
}

/// The parts of game `g-1`'s debrief that depend on how it ended; its launderer is E.
fn stub(outcome: &str, last_day: u8, verdict: &str, sars: Value) -> Value {
    json!({
        "game_id": "g-1",
        "outcome": outcome,
        "last_day": last_day,
        "verdict": { "text": verdict, "gloss": null },
        "launderer": "E",
        "sars": sars,
    })
}

const ENDING: [&str; 6] = [
    "game_id",
    "outcome",
    "last_day",
    "verdict",
    "launderer",
    "sars",
];

async fn ended_debrief(actions: &[&str]) -> Value {
    let s = TestServer::start().await;
    let token = s.player_with_seeded_game(actions).await;
    let (status, body) = status_and_json(debrief(&s, &token, "g-1").await).await;
    assert_eq!(status, 200);
    body
}

async fn assert_debrief(actions: &[&str], expected: Value) {
    let body = ended_debrief(actions).await;
    let ending: serde_json::Map<String, Value> = ENDING
        .iter()
        .map(|k| (k.to_string(), body[k].clone()))
        .collect();
    assert_eq!(Value::Object(ending), expected);
}

#[tokio::test]
async fn a_game_still_playing_has_no_debrief_yet() {
    let in_progress = (
        409,
        error_body(
            "game_in_progress",
            "the debrief opens once the game has ended",
        ),
    );
    for actions in [&[][..], &[SAR_C][..]] {
        let s = TestServer::start().await;
        let token = s.player_with_seeded_game(actions).await;
        assert_eq!(
            status_and_json(debrief(&s, &token, "g-1").await).await,
            in_progress
        );
    }
}

#[tokio::test]
async fn caught_on_day_2() {
    let sars = json!([sar(1, 2, "E", "launderer", "strangers pay in once")]);
    let expected = stub("caught", 2, "Nicked. [leak:verdict-caught]", sars);
    assert_debrief(&[SAR_E], expected).await;
}

#[tokio::test]
async fn out_of_sars_on_day_3() {
    // v1.json's decoy notes for C and A.
    let sars = json!([
        with_note(
            sar(1, 2, "C", "innocent", "burst of new senders"),
            "Many senders in a day means fan-in.",
            "One day of renewals, and the money stayed put. [leak:decoy-C]",
        ),
        with_note(
            sar(2, 3, "A", "innocent", "cash"),
            "Lots of cash means suspicious.",
            "The same cash payment to the same supplier every day. [leak:decoy-A]",
        ),
    ]);
    let expected = stub(
        "out_of_sars",
        3,
        "Wrong 'un. [leak:verdict-out-of-sars]",
        sars,
    );
    assert_debrief(&[SAR_C, SAR_A], expected).await;
}

#[tokio::test]
async fn closed_the_launderer_on_day_2_then_played_out() {
    // The close says nothing; the game ends on day 4 as closed the launderer.
    let expected = stub(
        "closed_launderer",
        4,
        "Shown the door. [leak:verdict-closed-launderer]",
        json!([]),
    );
    assert_debrief(&[CLOSE_E, END_DAY, END_DAY], expected).await;
}

#[tokio::test]
async fn money_gone_after_day_4() {
    let expected = stub(
        "money_gone",
        4,
        "Done a runner. [leak:verdict-money-gone]",
        json!([]),
    );
    assert_debrief(&[END_DAY, END_DAY, END_DAY], expected).await;
}

#[tokio::test]
async fn gave_up_on_day_2() {
    let expected = stub(
        "gave_up",
        2,
        "Fair enough. [leak:verdict-gave-up]",
        json!([]),
    );
    assert_debrief(&[GIVE_UP], expected).await;
}

/// Every field of `DebriefView`: only what the screen shows, and no feedback yet (DECISIONS.md).
#[tokio::test]
async fn the_whole_debrief_is_served() {
    let body = ended_debrief(&[GIVE_UP]).await;
    let mut keys: Vec<&str> = body
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "bracket",
            "brackets",
            "cash_out",
            "counterparties",
            "flow",
            "game_id",
            "last_day",
            "launderer",
            "launderer_text",
            "launderer_transactions",
            "laundering_txns",
            "outcome",
            "sars",
            "score",
            "typology",
            "typology_text",
            "verdict",
            "walkthrough",
        ]
    );
    assert_eq!(
        body["cash_out"],
        json!({ "day": 5, "minute": 50, "txn": "t36" })
    );
    assert_eq!(body["typology"], "gather_scatter");
    assert_eq!(
        body["laundering_txns"],
        json!(["t05", "t15", "t16", "t21", "t22", "t29", "t30", "t36"])
    );
    // E's 12 transactions and their 7 external accounts.
    assert_eq!(body["launderer_transactions"].as_array().unwrap().len(), 12);
    assert_eq!(body["counterparties"].as_array().unwrap().len(), 7);
    assert_eq!(body["flow"]["nodes"].as_array().unwrap().len(), 8);
    assert_eq!(
        body["flow"]["edges"][1],
        json!({
            "from": "acc_h_u1", "to": "acc_x_s2", "day": 1, "minute": 1380,
            "amount_usd": 1562.5, "visible": false
        })
    );
    assert_eq!(body["walkthrough"].as_array().unwrap().len(), 5);
}

/// The score on the wire: caught on day 2, every credit 1 until reasons are graded (EXPECTED.md,
/// "Scoring"). A–D open: 3 each, E: r × p = 3 × 1. 500 + ⌊99 × 15 ÷ 27⌋ = 555.
#[tokio::test]
async fn the_bracket_its_rubric_and_the_score_are_served() {
    let body = ended_debrief(&[SAR_E]).await;
    let caught = |attempt: u8, day: u8, floor: u32| json!({ "bracket": { "kind": "caught", "attempt": attempt, "day": day }, "floor": floor });
    assert_eq!(body["bracket"], caught(1, 2, 500));
    assert_eq!(
        body["brackets"],
        json!([
            caught(1, 2, 500),
            caught(1, 3, 400),
            caught(1, 4, 300),
            caught(2, 3, 200),
            caught(2, 4, 100),
            { "bracket": { "kind": "not_caught" }, "floor": 0 },
        ])
    );
    let open = |client: &str| json!({ "client": client, "rule": "open_innocent", "points": 3.0 });
    assert_eq!(
        body["score"],
        json!({
            "decision_days": 3,
            "clients": [
                open("A"), open("B"), open("C"), open("D"),
                {
                    "client": "E", "rule": "caught", "day": 2, "days_left": 3, "credit": 1.0,
                    "points": 3.0,
                },
            ],
            "earned": 15.0,
            "max": 27.0,
            "total": 555,
        })
    );
}

#[tokio::test]
async fn the_debrief_needs_a_player_token() {
    let s = TestServer::start().await;
    s.player_with_seeded_game(&[GIVE_UP]).await;
    let response = s.get("/api/v1/games/g-1/debrief").send().await.unwrap();
    assert_eq!(response.status(), 401);
}

#[tokio::test]
async fn someone_elses_debrief_looks_the_same_as_a_missing_one() {
    let s = TestServer::start().await;
    s.player_with_seeded_game(&[GIVE_UP]).await;
    let other = s.new_player().await;
    let not_found = (404, error_body("not_found", "not found"));
    assert_eq!(
        status_and_json(debrief(&s, &other, "g-1").await).await,
        not_found
    );
    assert_eq!(
        status_and_json(debrief(&s, &other, "g-2").await).await,
        not_found
    );
}
