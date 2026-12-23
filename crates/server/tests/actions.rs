//! Acting on a game (DESIGN.md §6.4): `POST /api/v1/games/{id}/actions` with End day's batch of
//! decisions and give up: the `If-Match` and `Idempotency-Key` preconditions, stored responses for retries,
//! `412` with the current view, a double tap, every outcome, each `422`, and reasons. Expected
//! values are worked out by hand in `fixtures/scenarios/fixture/EXPECTED.md`.

mod common;

use common::actions::{act, actions_path, close, decide, end_day, file_sar, give_up, key};
use common::{START_MS, TestServer, error_body, header, seq_uuid, txns_through};
use reqwest::Response;
use serde_json::{Value, json};

const START: &str = "/api/v1/scenarios/fixture/games";

const K1: &str = "11111111-1111-4111-8111-111111111111";
const K2: &str = "22222222-2222-4222-8222-222222222222";
const K3: &str = "33333333-3333-4333-8333-333333333333";
const K4: &str = "44444444-4444-4444-8444-444444444444";

/// A player with a game started over the API: player UUID 1, game UUID 2, at version 0.
async fn player_with_game(s: &TestServer) -> (String, String) {
    let token = s.new_player().await;
    let response = s.post(START).bearer_auth(&token).send().await.unwrap();
    assert_eq!(response.status(), 201);
    (token, seq_uuid(2))
}

async fn get_game(s: &TestServer, token: &str, id: &str) -> Value {
    let response = s
        .get_as(&format!("/api/v1/games/{id}"), token)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    response.json().await.unwrap()
}

/// Status, `ETag` and body text.
async fn parts(response: Response) -> (u16, Option<String>, String) {
    let status = response.status().as_u16();
    let tag = header(&response, "etag");
    (status, tag, response.text().await.unwrap())
}

/// Status, `ETag` and body JSON.
fn parsed((status, tag, body): (u16, Option<String>, String)) -> (u16, Option<String>, Value) {
    (status, tag, serde_json::from_str(&body).unwrap())
}

fn action_count(s: &TestServer) -> u32 {
    s.db()
        .query_row("SELECT COUNT(*) FROM actions", [], |r| r.get(0))
        .unwrap()
}

fn precondition_required() -> Value {
    error_body(
        "precondition_required",
        "an action needs If-Match and Idempotency-Key headers",
    )
}

fn txn_ids(view: &Value) -> Vec<String> {
    view["transactions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn end_day_returns_day_3_with_the_new_etag() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let response = act(&s, &token, &id, "\"v0\"", K1, &end_day()).await;
    assert_eq!(response.status(), 200);
    assert_eq!(header(&response, "etag").as_deref(), Some("\"v1\""));
    assert_eq!(
        header(&response, "content-type").as_deref(),
        Some("application/json")
    );
    let view: Value = response.json().await.unwrap();
    assert_eq!(view["game_id"], json!(id));
    assert_eq!(view["version"], json!(1));
    // EXPECTED.md: day 3 is a Saturday; nobody was decided on, so every client is open.
    assert_eq!(view["status"], playing(3, "saturday", 2));
    assert_eq!(ids(&view, "clients"), ["A", "B", "C", "D", "E"]);
    assert_eq!(txn_ids(&view), txns_through(28));
    // Reading the game afterwards gives the same view.
    assert_eq!(get_game(&s, &token, &id).await, view);
}

#[tokio::test]
async fn the_action_is_stored_with_its_key_response_and_time() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    s.clock().advance(5_000);
    let (_, _, body) = parts(act(&s, &token, &id, "\"v0\"", K1, &end_day()).await).await;
    let row: (String, u32, String, String, String, i64) = s
        .db()
        .query_row(
            "SELECT game_id, seq, idempotency_key, action, response, created_at FROM actions",
            [],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            },
        )
        .unwrap();
    assert_eq!(
        row,
        (
            id.clone(),
            1,
            K1.into(),
            r#"{"type":"end_day","decisions":[]}"#.into(),
            body,
            START_MS + 5_000
        )
    );
    let last_action_at: i64 = s
        .db()
        .query_row("SELECT last_action_at FROM games", [], |r| r.get(0))
        .unwrap();
    assert_eq!(last_action_at, START_MS + 5_000);
}

#[tokio::test]
async fn three_end_days_end_the_game_with_the_money_gone() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    for (tag, key) in [("\"v0\"", K1), ("\"v1\"", K2)] {
        assert_eq!(
            act(&s, &token, &id, tag, key, &end_day()).await.status(),
            200
        );
    }
    let response = act(&s, &token, &id, "\"v2\"", K3, &end_day()).await;
    assert_eq!(response.status(), 200);
    assert_eq!(header(&response, "etag").as_deref(), Some("\"v3\""));
    let view: Value = response.json().await.unwrap();
    // EXPECTED.md: End day 2, 3 and 4 with no SAR → money gone, last day 4.
    assert_eq!(view["status"]["state"], json!("ended"));
    assert_eq!(view["status"]["outcome"], json!("money_gone"));
    assert_eq!(view["status"]["last_day"], json!(4));
    assert_eq!(txn_ids(&view), txns_through(35));
}

#[tokio::test]
async fn an_action_on_an_ended_game_is_422_and_stores_nothing() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    for (tag, key) in [("\"v0\"", K1), ("\"v1\"", K2), ("\"v2\"", K3)] {
        assert_eq!(
            act(&s, &token, &id, tag, key, &end_day()).await.status(),
            200
        );
    }
    // The current version and a new key pass both preconditions; the rules refuse it.
    let refused = parts(act(&s, &token, &id, "\"v3\"", K4, &end_day()).await).await;
    let body = error_body("illegal_action", "the game has ended");
    assert_eq!(parsed(refused.clone()), (422, None, body));
    assert_eq!(action_count(&s), 3);
    // Nothing was stored for the key, so a retry is refused the same way.
    let again = parts(act(&s, &token, &id, "\"v3\"", K4, &end_day()).await).await;
    assert_eq!(again, refused);
}

#[tokio::test]
async fn a_missing_precondition_is_428_and_stores_nothing() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let only_key = s
        .post(&actions_path(&id))
        .bearer_auth(&token)
        .header("idempotency-key", K1);
    let only_if_match = s
        .post(&actions_path(&id))
        .bearer_auth(&token)
        .header("if-match", "\"v0\"");
    let neither = s.post(&actions_path(&id)).bearer_auth(&token);
    for request in [only_key, only_if_match, neither] {
        let response = request.json(&end_day()).send().await.unwrap();
        assert_eq!(response.status(), 428);
        assert_eq!(
            response.json::<Value>().await.unwrap(),
            precondition_required()
        );
    }
    assert_eq!(action_count(&s), 0);
}

#[tokio::test]
async fn an_idempotency_key_that_isnt_a_uuid_is_400() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    for key in ["", "retry-1", "11111111-1111-4111-8111-11111111111"] {
        let response = act(&s, &token, &id, "\"v0\"", key, &end_day()).await;
        assert_eq!(response.status(), 400);
        assert_eq!(
            response.json::<Value>().await.unwrap(),
            error_body("bad_request", "Idempotency-Key must be a UUID")
        );
    }
    assert_eq!(action_count(&s), 0);
}

#[tokio::test]
async fn a_body_that_isnt_an_action_is_400() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let request = || {
        s.post(&actions_path(&id))
            .bearer_auth(&token)
            .header("if-match", "\"v0\"")
            .header("idempotency-key", K1)
    };
    let unknown_type = request().json(&json!({ "type": "dance" }));
    let extra_field = request().json(&json!({ "type": "end_day", "day": 9 }));
    let not_json = request()
        .header("content-type", "application/json")
        .body("end day");
    let no_content_type = request().body(r#"{"type":"end_day"}"#);
    for request in [unknown_type, extra_field, not_json, no_content_type] {
        let response = request.send().await.unwrap();
        assert_eq!(response.status(), 400);
        let body: Value = response.json().await.unwrap();
        assert_eq!(body["code"], json!("bad_request"));
    }
    assert_eq!(action_count(&s), 0);
}

#[tokio::test]
async fn an_action_needs_a_player_token() {
    let s = TestServer::start().await;
    let (_, id) = player_with_game(&s).await;
    let response = s
        .post(&actions_path(&id))
        .header("if-match", "\"v0\"")
        .header("idempotency-key", K1)
        .json(&end_day())
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 401);
    assert_eq!(action_count(&s), 0);
}

#[tokio::test]
async fn acting_on_someone_elses_game_looks_the_same_as_a_missing_one() {
    let s = TestServer::start().await;
    let (_, id) = player_with_game(&s).await;
    let other = s.new_player().await;
    let missing = parts(act(&s, &other, "no-such-game", "\"v0\"", K1, &end_day()).await).await;
    let not_mine = parts(act(&s, &other, &id, "\"v0\"", K1, &end_day()).await).await;
    let body = error_body("not_found", "not found");
    assert_eq!(parsed(missing.clone()), (404, None, body));
    assert_eq!(not_mine, missing);
    assert_eq!(action_count(&s), 0);
}

#[tokio::test]
async fn a_retried_key_gets_the_stored_response_and_nothing_is_applied_again() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let first = parts(act(&s, &token, &id, "\"v0\"", K1, &end_day()).await).await;
    assert_eq!((first.0, first.1.as_deref()), (200, Some("\"v1\"")));
    // The same key again: the same status, ETag and bytes, whatever If-Match and body say.
    let give_up = json!({ "type": "give_up" });
    for (tag, body) in [
        ("\"v0\"", end_day()),
        ("\"v7\"", end_day()),
        ("\"v0\"", give_up),
    ] {
        let retry = parts(act(&s, &token, &id, tag, K1, &body).await).await;
        assert_eq!(retry, first);
    }
    assert_eq!(action_count(&s), 1);
    assert_eq!(get_game(&s, &token, &id).await["status"]["day"], json!(3));
}

#[tokio::test]
async fn a_retry_after_the_game_moved_on_still_gets_its_own_response() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let first = parts(act(&s, &token, &id, "\"v0\"", K1, &end_day()).await).await;
    let second = parts(act(&s, &token, &id, "\"v1\"", K2, &end_day()).await).await;
    assert_eq!(second.1.as_deref(), Some("\"v2\""));
    let retry = parts(act(&s, &token, &id, "\"v0\"", K1, &end_day()).await).await;
    assert_eq!(retry, first);
    assert_eq!(action_count(&s), 2);
}

#[tokio::test]
async fn a_key_is_the_same_key_in_any_case() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let upper = "ABCDEFAB-1111-4111-8111-111111111111";
    let first = parts(act(&s, &token, &id, "\"v0\"", upper, &end_day()).await).await;
    let lower = upper.to_lowercase();
    let retry = parts(act(&s, &token, &id, "\"v0\"", &lower, &end_day()).await).await;
    assert_eq!(retry, first);
    let stored: String = s
        .db()
        .query_row("SELECT idempotency_key FROM actions", [], |r| r.get(0))
        .unwrap();
    assert_eq!(stored, lower);
}

#[tokio::test]
async fn keys_are_per_game() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    assert_eq!(
        act(&s, &token, &id, "\"v0\"", K1, &end_day())
            .await
            .status(),
        200
    );
    // A second player's game (player UUID 3, game UUID 4) may use the same key.
    let other = s.new_player().await;
    let started = s.post(START).bearer_auth(&other).send().await.unwrap();
    assert_eq!(started.status(), 201);
    let theirs = seq_uuid(4);
    let response = act(&s, &other, &theirs, "\"v0\"", K1, &end_day()).await;
    assert_eq!(response.status(), 200);
    let view: Value = response.json().await.unwrap();
    assert_eq!(view["game_id"], json!(theirs));
    assert_eq!(action_count(&s), 2);
}

#[tokio::test]
async fn a_stale_if_match_is_412_with_the_current_view() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    assert_eq!(
        act(&s, &token, &id, "\"v0\"", K1, &end_day())
            .await
            .status(),
        200
    );
    let current = get_game(&s, &token, &id).await;
    for tag in ["\"v0\"", "\"v2\"", "W/\"v1\"", "*"] {
        let response = act(&s, &token, &id, tag, K2, &end_day()).await;
        assert_eq!(response.status(), 412, "If-Match: {tag}");
        let body: Value = response.json().await.unwrap();
        assert_eq!(body["code"], json!("version_mismatch"));
        assert_eq!(body["message"], json!("this game has moved on"));
        assert_eq!(body["game_id"], json!(null));
        let view = &body["current_view"];
        // The game after one End day: version 1, day 3.
        assert_eq!(view["version"], json!(1));
        assert_eq!(view["status"]["day"], json!(3));
        assert_eq!(*view, current);
    }
    assert_eq!(action_count(&s), 1);
    // Nothing was stored for K2, so it can act once it names the current version.
    assert_eq!(
        act(&s, &token, &id, "\"v1\"", K2, &end_day())
            .await
            .status(),
        200
    );
}

#[tokio::test]
async fn a_list_in_if_match_holding_the_current_version_matches() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let response = act(&s, &token, &id, "\"v5\", \"v0\"", K1, &end_day()).await;
    assert_eq!(response.status(), 200);
    assert_eq!(header(&response, "etag").as_deref(), Some("\"v1\""));
}

#[tokio::test]
async fn a_double_tap_applies_once_and_the_second_tap_gets_412() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let body = end_day();
    let (a, b) = tokio::join!(
        act(&s, &token, &id, "\"v0\"", K1, &body),
        act(&s, &token, &id, "\"v0\"", K2, &body),
    );
    let mut statuses = [a.status().as_u16(), b.status().as_u16()];
    statuses.sort_unstable();
    assert_eq!(statuses, [200, 412]);
    assert_eq!(action_count(&s), 1);
    assert_eq!(get_game(&s, &token, &id).await["version"], json!(1));
}

#[tokio::test]
async fn a_double_tap_retrying_one_key_gets_the_same_response_twice() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let body = end_day();
    let (a, b) = tokio::join!(
        act(&s, &token, &id, "\"v0\"", K1, &body),
        act(&s, &token, &id, "\"v0\"", K1, &body),
    );
    let (a, b) = (parts(a).await, parts(b).await);
    assert_eq!((a.0, a.1.as_deref()), (200, Some("\"v1\"")));
    assert_eq!(b, a);
    assert_eq!(action_count(&s), 1);
}

#[tokio::test]
async fn a_stored_response_survives_a_restart() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let first = parts(act(&s, &token, &id, "\"v0\"", K1, &end_day()).await).await;
    let s = s.restart().await;
    let retry = parts(act(&s, &token, &id, "\"v0\"", K1, &end_day()).await).await;
    assert_eq!(retry, first);
    assert_eq!(action_count(&s), 1);
}

/// Apply `steps` in order from version 0, step *n* with [`key`]`(n)` and `If-Match: "v<n-1>"`.
/// Every step but the last must be `200`; the last one's response is returned.
async fn play(s: &TestServer, token: &str, id: &str, steps: &[Value]) -> Response {
    let (last, before) = steps.split_last().unwrap();
    for (n, step) in (1..).zip(before) {
        let tag = format!("\"v{}\"", n - 1);
        let response = act(s, token, id, &tag, &key(n), step).await;
        assert_eq!(response.status(), 200, "step {n}: {step}");
    }
    let n = u32::try_from(steps.len()).unwrap();
    act(s, token, id, &format!("\"v{}\"", n - 1), &key(n), last).await
}

#[tokio::test]
async fn a_reason_is_at_most_500_characters() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    // Characters, not bytes: "é" is two bytes in UTF-8.
    for too_long in ["é".repeat(501), "a".repeat(501)] {
        let response = act(&s, &token, &id, "\"v0\"", K1, &file_sar("E", &too_long)).await;
        assert_eq!(response.status(), 400);
        assert_eq!(
            response.json::<Value>().await.unwrap(),
            error_body("bad_request", "a reason is at most 500 characters")
        );
    }
    assert_eq!(action_count(&s), 0);
    let longest = "é".repeat(500);
    let response = act(&s, &token, &id, "\"v0\"", K1, &file_sar("E", &longest)).await;
    assert_eq!(response.status(), 200);
    let view: Value = response.json().await.unwrap();
    assert_eq!(view["sars"][0]["reason"], json!(longest));
}

/// DESIGN.md §2.2's words for `outcome`.
fn verdict(outcome: &str) -> Value {
    let (headline, detail) = match outcome {
        "caught" => (
            "You caught the launderer",
            "Your report went in before the money got away.",
        ),
        "closed_launderer" => (
            "You cleared the launderer",
            "You closed their case without a report, and the money got away.",
        ),
        "out_of_sars" => (
            "You're out of reports",
            "Both went to innocent clients, and the launderer got away.",
        ),
        "money_gone" => (
            "The money's gone",
            "The launderer cashed out before you reported them.",
        ),
        "gave_up" => (
            "You gave up",
            "The case is closed, and the launderer got away.",
        ),
        _ => unreachable!("{outcome}"),
    };
    json!({ "headline": headline, "detail": detail })
}

/// An ended status, with its verdict.
fn ended(outcome: &str, last_day: u8) -> Value {
    json!({ "state": "ended", "outcome": outcome, "last_day": last_day,
            "verdict": verdict(outcome), "due_out": null })
}

/// Caught on day 4, the last day of play: the cash-out `t36` was due out at 00:50 on day 5.
fn caught_just_in_time() -> Value {
    let mut status = ended("caught", 4);
    status["due_out"] = json!(50);
    status
}

fn sar(index: u8, day: u8, client: &str, result: &str, reason: &str) -> Value {
    json!({ "index": index, "day": day, "client": client, "result": result, "reason": reason })
}

/// `200` with `ETag: "v<version>"`; the view.
async fn ok_view(response: Response, version: u32) -> Value {
    assert_eq!(response.status(), 200);
    let tag = format!("\"v{version}\"");
    assert_eq!(header(&response, "etag"), Some(tag));
    let view: Value = response.json().await.unwrap();
    assert_eq!(view["version"], json!(version));
    view
}

async fn assert_illegal(response: Response, message: &str) {
    let body = error_body("illegal_action", message);
    assert_eq!(parsed(parts(response).await), (422, None, body));
}

const WHY_E: &str = "strangers pay in once, then it goes abroad";
const WHY_C: &str = "burst of new senders";

fn ids(view: &Value, list: &str) -> Vec<String> {
    view[list]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            c[if list == "clients" { "id" } else { "client" }]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect()
}

fn playing(day: u8, weekday: &str, sars_left: u8) -> Value {
    json!({ "state": "playing", "day": day, "weekday": weekday, "sars_left": sars_left })
}

fn resolved(client: &str, name: &str, day: u8, reason: &str) -> Value {
    json!({ "client": client, "name": name, "day": day, "reason": reason })
}

// EXPECTED.md, "The state machine on the fixture": one test per path.

#[tokio::test]
async fn a_sar_on_e_at_the_end_of_day_2_is_caught() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let steps = [file_sar("E", WHY_E)];
    let view = ok_view(play(&s, &token, &id, &steps).await, 1).await;
    assert_eq!(view["status"], ended("caught", 2));
    assert_eq!(view["sars"], json!([sar(1, 2, "E", "launderer", WHY_E)]));
    assert_eq!(view["resolved"], json!([]));
    assert_eq!(view["banner"], json!(null));
    assert_eq!(txn_ids(&view), txns_through(18));
}

#[tokio::test]
async fn a_sar_on_e_at_the_end_of_day_4_is_caught() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let steps = [end_day(), end_day(), file_sar("E", "why E")];
    let view = ok_view(play(&s, &token, &id, &steps).await, 3).await;
    assert_eq!(view["status"], caught_just_in_time());
    assert_eq!(view["sars"], json!([sar(1, 4, "E", "launderer", "why E")]));
    assert_eq!(txn_ids(&view), txns_through(35));
}

#[tokio::test]
async fn a_sar_on_e_with_closes_the_same_night_is_caught() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let batch = decide(&[("A", "close", "why A"), ("E", "sar", WHY_E)]);
    let view = ok_view(play(&s, &token, &id, &[batch]).await, 1).await;
    assert_eq!(view["status"], ended("caught", 2));
    assert_eq!(
        view["resolved"],
        json!([resolved("A", "Test Street Bakery", 2, "why A")])
    );
}

#[tokio::test]
async fn closing_e_plays_on_to_the_last_day_then_closed_the_launderer() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let steps = [end_day(), close("E", "quiet lessons")];
    let view = ok_view(play(&s, &token, &id, &steps).await, 2).await;
    assert_eq!(view["status"], playing(4, "sunday", 2));
    assert_eq!(ids(&view, "clients"), ["A", "B", "C", "D"]);
    let response = act(&s, &token, &id, "\"v2\"", &key(3), &end_day()).await;
    let view = ok_view(response, 3).await;
    assert_eq!(view["status"], ended("closed_launderer", 4));
    assert_eq!(
        view["resolved"],
        json!([resolved(
            "E",
            "Fixture School of Motoring",
            3,
            "quiet lessons"
        )])
    );
    assert_eq!(view["sars"], json!([]));
}

#[tokio::test]
async fn closing_every_client_ends_the_game() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let batch = decide(&[
        ("A", "close", "why A"),
        ("B", "close", "why B"),
        ("C", "sar", WHY_C),
        ("D", "close", "why D"),
        ("E", "close", "why E"),
    ]);
    let view = ok_view(play(&s, &token, &id, &[batch]).await, 1).await;
    assert_eq!(view["status"], ended("closed_launderer", 2));
    assert_eq!(view["sars"], json!([sar(1, 2, "C", "innocent", WHY_C)]));
}

#[tokio::test]
async fn a_close_moves_the_client_off_the_tabs_to_the_resolved_list() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let view = ok_view(play(&s, &token, &id, &[close("B", "salary in")]).await, 1).await;
    assert_eq!(view["status"], playing(3, "saturday", 2));
    assert_eq!(ids(&view, "clients"), ["A", "C", "D", "E"]);
    assert_eq!(
        view["resolved"],
        json!([resolved("B", "Robin Testwell", 2, "salary in")])
    );
    assert_eq!(view["banner"], json!(null));
    // B's own t03 and t23 leave the view; t24 (B pays A) stays.
    let mut expected = txns_through(28);
    expected.retain(|t| t != "t03" && t != "t23");
    assert_eq!(txn_ids(&view), expected);
}

#[tokio::test]
async fn a_wrong_sar_on_day_2_clears_c_and_moves_to_day_3() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let steps = [file_sar("C", WHY_C)];
    let view = ok_view(play(&s, &token, &id, &steps).await, 1).await;
    assert_eq!(view["status"], playing(3, "saturday", 1));
    assert_eq!(
        view["banner"],
        json!({ "client": "C", "result": "innocent" })
    );
    assert_eq!(ids(&view, "clients"), ["A", "B", "D", "E"]);
    assert_eq!(
        view["resolved"],
        json!([resolved("C", "Testmoor Athletic FC", 2, WHY_C)])
    );
    assert_eq!(view["sars"], json!([sar(1, 2, "C", "innocent", WHY_C)]));
    // C's t10–t13 and t26 leave the view.
    let mut expected = txns_through(28);
    expected.retain(|t| !["t10", "t11", "t12", "t13", "t26"].contains(&t.as_str()));
    assert_eq!(txn_ids(&view), expected);
}

#[tokio::test]
async fn a_second_wrong_sar_is_out_of_sars() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let steps = [file_sar("C", "why C"), file_sar("A", "why A")];
    let view = ok_view(play(&s, &token, &id, &steps).await, 2).await;
    assert_eq!(view["status"], ended("out_of_sars", 3));
    assert_eq!(ids(&view, "resolved"), ["C", "A"]);
    assert_eq!(view["banner"], json!(null));
    let sars = json!([
        sar(1, 2, "C", "innocent", "why C"),
        sar(2, 3, "A", "innocent", "why A")
    ]);
    assert_eq!(view["sars"], sars);
}

#[tokio::test]
async fn a_sar_on_e_after_a_wrong_one_is_caught() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let steps = [file_sar("C", "why C"), file_sar("E", "why E")];
    let view = ok_view(play(&s, &token, &id, &steps).await, 2).await;
    assert_eq!(view["status"], ended("caught", 3));
    let sars = json!([
        sar(1, 2, "C", "innocent", "why C"),
        sar(2, 3, "E", "launderer", "why E")
    ]);
    assert_eq!(view["sars"], sars);
}

#[tokio::test]
async fn end_day_3_and_4_after_a_wrong_sar_is_money_gone() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let steps = [file_sar("C", "why C"), end_day(), end_day()];
    let view = ok_view(play(&s, &token, &id, &steps).await, 3).await;
    assert_eq!(view["status"], ended("money_gone", 4));
    assert_eq!(ids(&view, "resolved"), ["C"]);
}

#[tokio::test]
async fn a_wrong_first_sar_on_day_4_is_money_gone_with_no_extra_day() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let steps = [end_day(), end_day(), file_sar("C", "why C")];
    let view = ok_view(play(&s, &token, &id, &steps).await, 3).await;
    assert_eq!(view["status"], ended("money_gone", 4));
    assert_eq!(view["sars"], json!([sar(1, 4, "C", "innocent", "why C")]));
}

#[tokio::test]
async fn giving_up_ends_the_game_on_that_day() {
    let paths = [
        (vec![give_up()], 2),
        (vec![end_day(), give_up()], 3),
        (vec![file_sar("C", "why C"), give_up()], 3),
        (vec![end_day(), end_day(), give_up()], 4),
    ];
    for (steps, day) in paths {
        let s = TestServer::start().await;
        let (token, id) = player_with_game(&s).await;
        // Giving up doesn't move the day on, but it's an action, so the version still goes up:
        // a game that ended on day d is version d − 1.
        let view = ok_view(play(&s, &token, &id, &steps).await, u32::from(day) - 1).await;
        assert_eq!(view["status"], ended("gave_up", day), "day {day}");
        assert_eq!(view["banner"], json!(null));
    }
}

// ── Refused batches: 422, nothing stored, the key stays free ───────────────────────────────

/// Plays `before`, then sends `batch` at the next version: `422` with `message`, nothing stored,
/// and the same key then works for an empty batch.
async fn assert_batch_refused(before: &[Value], batch: Value, message: &str) {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let n = u32::try_from(before.len()).unwrap();
    if n > 0 {
        ok_view(play(&s, &token, &id, before).await, n).await;
    }
    let tag = format!("\"v{n}\"");
    let refused = act(&s, &token, &id, &tag, &key(n + 1), &batch).await;
    assert_illegal(refused, message).await;
    assert_eq!(action_count(&s), n);
    let response = act(&s, &token, &id, &tag, &key(n + 1), &end_day()).await;
    ok_view(response, n + 1).await;
}

#[tokio::test]
async fn a_decision_on_an_unknown_client_is_422() {
    let batch = decide(&[("A", "close", "why A"), ("Z", "close", "why Z")]);
    assert_batch_refused(&[], batch, "there is no client Z").await;
}

#[tokio::test]
async fn a_decision_on_a_cleared_client_is_422() {
    let message = "client C was closed or cleared on an earlier day";
    assert_batch_refused(&[file_sar("C", "why C")], file_sar("C", "again"), message).await;
}

#[tokio::test]
async fn a_decision_on_a_closed_client_is_422() {
    let message = "client B was closed or cleared on an earlier day";
    assert_batch_refused(&[close("B", "why B")], close("B", "again"), message).await;
}

#[tokio::test]
async fn two_decisions_for_one_client_are_422() {
    let batch = decide(&[("A", "close", "why A"), ("A", "sar", "why A")]);
    assert_batch_refused(&[], batch, "client A has more than one decision").await;
}

#[tokio::test]
async fn two_sars_in_a_batch_are_422() {
    // The SAR on E would catch them: still nothing is applied.
    let batch = decide(&[("E", "sar", "why E"), ("A", "sar", "why A")]);
    assert_batch_refused(&[], batch, "only one SAR can be filed a day").await;
}

#[tokio::test]
async fn a_day_that_closes_every_open_client_is_422() {
    let batch = decide(&[
        ("A", "close", "why A"),
        ("B", "close", "why B"),
        ("C", "close", "why C"),
        ("D", "close", "why D"),
        ("E", "close", "why E"),
    ]);
    let message = "a day can't close every open client: keep one open or file a SAR";
    assert_batch_refused(&[], batch, message).await;
}

#[tokio::test]
async fn a_blank_reason_is_422() {
    let batch = decide(&[("A", "close", "why A"), ("D", "close", "   ")]);
    assert_batch_refused(&[], batch, "the decision on client D needs a reason").await;
}

#[tokio::test]
async fn an_action_after_the_end_is_422_and_stores_nothing() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let steps = [file_sar("E", "why E"), file_sar("A", "why A")];
    let refused = play(&s, &token, &id, &steps).await;
    assert_illegal(refused, "the game has ended").await;
    let refused = act(&s, &token, &id, "\"v1\"", &key(3), &give_up()).await;
    assert_illegal(refused, "the game has ended").await;
    assert_eq!(action_count(&s), 1);
}

#[tokio::test]
async fn the_old_actions_are_400() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    for old in [
        json!({ "type": "end_day" }),
        json!({ "type": "file_sar", "client": "E", "reason": "why E" }),
    ] {
        let response = act(&s, &token, &id, "\"v0\"", K1, &old).await;
        assert_eq!(response.status(), 400, "{old}");
    }
    assert_eq!(action_count(&s), 0);
}

#[tokio::test]
async fn decisions_and_their_reasons_are_stored_with_the_action() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let steps = [
        decide(&[("C", "sar", WHY_C), ("B", "close", "why B")]),
        end_day(),
    ];
    ok_view(play(&s, &token, &id, &steps).await, 2).await;
    let db = s.db();
    let mut query = db
        .prepare("SELECT action FROM actions ORDER BY seq")
        .unwrap();
    let stored: Vec<String> = query
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    let expected = [
        r#"{"type":"end_day","decisions":[{"client":"C","decision":"sar","reason":"burst of new senders"},{"client":"B","decision":"close","reason":"why B"}]}"#,
        r#"{"type":"end_day","decisions":[]}"#,
    ];
    assert_eq!(stored, expected);
}

#[tokio::test]
async fn reasons_are_shown_on_resume_and_after_a_restart() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let steps = [decide(&[("C", "sar", WHY_C), ("B", "close", "why B")])];
    let view = ok_view(play(&s, &token, &id, &steps).await, 1).await;
    assert_eq!(view["sars"][0]["reason"], json!(WHY_C));
    assert_eq!(view["resolved"][1]["reason"], json!("why B"));
    assert_eq!(get_game(&s, &token, &id).await, view);
    // A restart rebuilds the game from the stored actions.
    let s = s.restart().await;
    assert_eq!(get_game(&s, &token, &id).await, view);
}

#[tokio::test]
async fn a_retried_sar_that_ended_the_game_gets_its_stored_response() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let first = parts(play(&s, &token, &id, &[file_sar("E", "why E")]).await).await;
    assert_eq!((first.0, first.1.as_deref()), (200, Some("\"v1\"")));
    // A double tap's second request, or a retry after a lost response: not "the game has ended".
    for body in [file_sar("E", "why E"), give_up()] {
        let retry = parts(act(&s, &token, &id, "\"v0\"", &key(1), &body).await).await;
        assert_eq!(retry, first);
    }
    assert_eq!(action_count(&s), 1);
}
