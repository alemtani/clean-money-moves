//! The debrief (DESIGN.md §6.4, §6.7): `GET /api/v1/games/{id}/debrief`. `409` while the game
//! is playing, the deterministic debrief once it has ended, ownership `404`. What's in it is
//! checked in `crates/game/tests/debrief.rs`; here, that it's served whole. Expected values are
//! from `fixtures/scenarios/fixture/EXPECTED.md` ("Setup": the launderer is E; "The state machine
//! on the fixture") and the answer key in `v1.json`, read by hand.

mod common;

use common::actions::{close, days_kept, give_up, report, start_day, then, watch};
use common::{TestServer, error_body, status_and_json};
use reqwest::Response;
use serde_json::{Value, json};

/// Day 1 up to E, everyone before them kept.
fn until_e() -> Vec<Value> {
    vec![start_day(), watch("A"), watch("D"), watch("B")]
}

async fn debrief(s: &TestServer, token: &str, id: &str) -> Response {
    s.get_as(&format!("/api/v1/games/{id}/debrief"), token)
        .send()
        .await
        .unwrap()
}

/// The parts of game `g-1`'s debrief that depend on how it ended; its launderer is E.
fn stub(outcome: &str, last_day: u8) -> Value {
    json!({
        "game_id": "g-1",
        "outcome": outcome,
        "last_day": last_day,
        "verdict": common::verdict(outcome),
        "launderer": "E",
        "reveal": "It was Fixture School of Motoring.",
    })
}

const ENDING: [&str; 6] = [
    "game_id",
    "outcome",
    "last_day",
    "verdict",
    "launderer",
    "reveal",
];

async fn ended_debrief(actions: &[Value]) -> Value {
    let s = TestServer::start().await;
    let token = s.player_with_seeded_game(actions).await;
    let (status, body) = status_and_json(debrief(&s, &token, "g-1").await).await;
    assert_eq!(status, 200);
    body
}

async fn assert_debrief(actions: &[Value], expected: Value) {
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
    for actions in [vec![], days_kept(1)] {
        let s = TestServer::start().await;
        let token = s.player_with_seeded_game(&actions).await;
        assert_eq!(
            status_and_json(debrief(&s, &token, "g-1").await).await,
            in_progress
        );
    }
}

#[tokio::test]
async fn caught_on_day_1() {
    let actions = then(until_e(), [report("E")]);
    assert_debrief(&actions, stub("caught", 1)).await;
}

#[tokio::test]
async fn out_of_reports_on_day_2() {
    let day_1 = vec![start_day(), report("A"), watch("D"), watch("B"), watch("E")];
    let actions = then(day_1, [start_day(), report("D")]);
    assert_debrief(&actions, stub("out_of_reports", 2)).await;
}

#[tokio::test]
async fn closed_the_launderer_on_day_1() {
    let actions = then(until_e(), [close("E")]);
    assert_debrief(&actions, stub("closed_launderer", 1)).await;
}

#[tokio::test]
async fn money_gone_after_day_4() {
    assert_debrief(&days_kept(4), stub("money_gone", 4)).await;
}

#[tokio::test]
async fn gave_up_on_day_1() {
    assert_debrief(&[give_up()], stub("gave_up", 1)).await;
}

/// Every field of `DebriefView`: only what the screen shows.
#[tokio::test]
async fn the_whole_debrief_is_served() {
    let body = ended_debrief(&then(days_kept(1), [start_day(), give_up()])).await;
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
            "brackets",
            "cash_out",
            "counterparties",
            "flow",
            "game_id",
            "last_day",
            "launderer",
            "launderer_transactions",
            "laundering_txns",
            "others",
            "outcome",
            "reveal",
            "score",
            "takeaways",
            "trail",
            "typology",
            "typology_text",
            "verdict",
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
            "amount_home": 1250.0, "visible": false
        })
    );
    // Given up on day 2: days 1 and 2, then 3 to 5.
    let sections = body["trail"]["sections"].as_array().unwrap();
    let days: Vec<usize> = sections
        .iter()
        .map(|s| s["days"].as_array().unwrap().len())
        .collect();
    assert_eq!(days, [2, 3]);
    assert_eq!(
        sections[0]["days"][1]["you"],
        json!("They were still waiting to be seen.")
    );
    // A, B and D: C came up and was never decided on.
    assert_eq!(body["others"].as_array().unwrap().len(), 3);
}

/// The score and its rubric on the wire (EXPECTED.md, "Scoring"): A closed of the three alerts that
/// came up, and E caught on day 1 on the first report, 700 + 33.
#[tokio::test]
async fn the_score_and_its_rubric_are_served() {
    let day_1 = [start_day(), close("A"), watch("D"), watch("B"), report("E")];
    let body = ended_debrief(&day_1).await;
    let caught = |attempt: u8, day: u8, floor: u32| json!({ "bracket": { "kind": "caught", "attempt": attempt, "day": day }, "floor": floor });
    let points = |client: &str, name: &str, points: u32| json!({ "client": client, "name": name, "points": points });
    assert_eq!(
        body["score"],
        json!({
            "bracket": caught(1, 1, 700),
            "clients": [
                points("A", "Test Street Bakery", 1),
                points("B", "Robin Testwell", 0),
                points("D", "Test Travel", 0),
                points("E", "Fixture School of Motoring", 0),
            ],
            "alerts_closed": 1,
            "alerts_came_up": 3,
            "total": 733
        })
    );
    assert_eq!(
        body["brackets"],
        json!([
            caught(1, 1, 700),
            caught(1, 2, 600),
            caught(1, 3, 500),
            caught(1, 4, 400),
            caught(2, 2, 300),
            caught(2, 3, 200),
            caught(2, 4, 100),
            { "bracket": { "kind": "not_caught" }, "floor": 0 },
        ])
    );
}

#[tokio::test]
async fn the_debrief_needs_a_player_token() {
    let s = TestServer::start().await;
    s.player_with_seeded_game(&[give_up()]).await;
    let response = s.get("/api/v1/games/g-1/debrief").send().await.unwrap();
    assert_eq!(response.status(), 401);
}

#[tokio::test]
async fn someone_elses_debrief_looks_the_same_as_a_missing_one() {
    let s = TestServer::start().await;
    s.player_with_seeded_game(&[give_up()]).await;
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
