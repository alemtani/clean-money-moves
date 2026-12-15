//! Acting on a game (DESIGN.md §6.4): `POST /api/v1/games/{id}/actions` with End day, File SAR
//! and give up: the `If-Match` and `Idempotency-Key` preconditions, stored responses for retries,
//! `412` with the current view, a double tap, every outcome, each `422`, and SAR reasons. Expected
//! values are worked out by hand in `fixtures/scenarios/fixture/EXPECTED.md`.

mod common;

use common::actions::{act, actions_path, end_day, file_sar, give_up, key};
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
async fn end_day_returns_day_2_with_the_new_etag() {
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
    // EXPECTED.md: day 2 is a Friday; SARs open on day 2 and nobody is cleared, so every client
    // is a candidate.
    assert_eq!(
        view["status"],
        json!({ "state": "playing", "day": 2, "weekday": "friday", "sars_left": 2,
                "sar_candidates": ["A", "B", "C", "D", "E", "F"] })
    );
    assert_eq!(txn_ids(&view), txns_through(22));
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
            r#"{"type":"end_day"}"#.into(),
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
    // EXPECTED.md: End day 1, 2 and 3 with no SAR → money gone, last day 3.
    assert_eq!(view["status"]["state"], json!("ended"));
    assert_eq!(view["status"]["outcome"], json!("money_gone"));
    assert_eq!(view["status"]["last_day"], json!(3));
    assert_eq!(txn_ids(&view), txns_through(34));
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
    assert_eq!(get_game(&s, &token, &id).await["status"]["day"], json!(2));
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
        // The game after one End day: version 1, day 2.
        assert_eq!(view["version"], json!(1));
        assert_eq!(view["status"]["day"], json!(2));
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
async fn a_sar_reason_is_at_most_500_characters() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    assert_eq!(play(&s, &token, &id, &[end_day()]).await.status(), 200);
    // Characters, not bytes: "é" is two bytes in UTF-8.
    for too_long in ["é".repeat(501), "a".repeat(501)] {
        let response = act(
            &s,
            &token,
            &id,
            "\"v1\"",
            K2,
            &file_sar("C", Some(&too_long)),
        )
        .await;
        assert_eq!(response.status(), 400);
        assert_eq!(
            response.json::<Value>().await.unwrap(),
            error_body("bad_request", "a SAR reason is at most 500 characters")
        );
    }
    assert_eq!(action_count(&s), 1);
    let longest = "é".repeat(500);
    let response = act(
        &s,
        &token,
        &id,
        "\"v1\"",
        K2,
        &file_sar("C", Some(&longest)),
    )
    .await;
    assert_eq!(response.status(), 200);
    let view: Value = response.json().await.unwrap();
    assert_eq!(view["sars"][0]["reason"], json!(longest));
}

/// An ended status, with the fixture's verdict line for `outcome` (copied from `v1.json`).
fn ended(outcome: &str, last_day: u8) -> Value {
    let text = match outcome {
        "caught" => "Nicked. [leak:verdict-caught]",
        "out_of_sars" => "Wrong 'un. [leak:verdict-out-of-sars]",
        "money_gone" => "Done a runner. [leak:verdict-money-gone]",
        "gave_up" => "Fair enough. [leak:verdict-gave-up]",
        _ => unreachable!("{outcome}"),
    };
    json!({ "state": "ended", "outcome": outcome, "last_day": last_day,
            "verdict": { "text": text, "gloss": null }, "due_out": null })
}

/// Caught on day 3, the last day of play: the cash-out `t36` was due out at 00:40 on day 4.
fn caught_just_in_time() -> Value {
    let mut status = ended("caught", 3);
    status["due_out"] = json!(40);
    status
}

fn sar(index: u8, day: u8, client: &str, result: &str, reason: Option<&str>) -> Value {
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

const WHY_C: &str = "strangers pay in once, then it goes abroad";
const WHY_D: &str = "burst of new senders";

// EXPECTED.md, "The state machine on the fixture": one test per path.

#[tokio::test]
async fn a_sar_on_c_at_the_end_of_day_2_is_caught() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let steps = [end_day(), file_sar("C", Some(WHY_C))];
    let view = ok_view(play(&s, &token, &id, &steps).await, 2).await;
    assert_eq!(view["status"], ended("caught", 2));
    assert_eq!(
        view["sars"],
        json!([sar(1, 2, "C", "launderer", Some(WHY_C))])
    );
    assert_eq!(view["cleared"], json!([]));
    assert_eq!(view["banner"], json!(null));
    assert_eq!(txn_ids(&view), txns_through(22));
}

#[tokio::test]
async fn a_sar_on_c_at_the_end_of_day_3_is_caught() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let steps = [end_day(), end_day(), file_sar("C", None)];
    let view = ok_view(play(&s, &token, &id, &steps).await, 3).await;
    assert_eq!(view["status"], caught_just_in_time());
    assert_eq!(view["sars"], json!([sar(1, 3, "C", "launderer", None)]));
    assert_eq!(txn_ids(&view), txns_through(34));
}

#[tokio::test]
async fn a_wrong_sar_on_day_2_clears_d_and_moves_to_day_3() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let steps = [end_day(), file_sar("D", Some(WHY_D))];
    let view = ok_view(play(&s, &token, &id, &steps).await, 2).await;
    assert_eq!(
        view["status"],
        json!({ "state": "playing", "day": 3, "weekday": "saturday", "sars_left": 1,
                "sar_candidates": ["A", "B", "C", "E", "F"] })
    );
    assert_eq!(
        view["banner"],
        json!({ "client": "D", "result": "innocent" })
    );
    assert_eq!(view["cleared"], json!(["D"]));
    assert_eq!(
        view["sars"],
        json!([sar(1, 2, "D", "innocent", Some(WHY_D))])
    );
    assert_eq!(txn_ids(&view), txns_through(34));
}

#[tokio::test]
async fn a_second_wrong_sar_is_out_of_sars() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let steps = [end_day(), file_sar("D", None), file_sar("A", None)];
    let view = ok_view(play(&s, &token, &id, &steps).await, 3).await;
    assert_eq!(view["status"], ended("out_of_sars", 3));
    assert_eq!(view["cleared"], json!(["D", "A"]));
    assert_eq!(view["banner"], json!(null));
    let sars = json!([
        sar(1, 2, "D", "innocent", None),
        sar(2, 3, "A", "innocent", None)
    ]);
    assert_eq!(view["sars"], sars);
}

#[tokio::test]
async fn a_sar_on_c_after_a_wrong_one_is_caught() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let steps = [end_day(), file_sar("D", None), file_sar("C", None)];
    let view = ok_view(play(&s, &token, &id, &steps).await, 3).await;
    assert_eq!(view["status"], caught_just_in_time());
    let sars = json!([
        sar(1, 2, "D", "innocent", None),
        sar(2, 3, "C", "launderer", None)
    ]);
    assert_eq!(view["sars"], sars);
}

#[tokio::test]
async fn end_day_3_after_a_wrong_sar_is_money_gone() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let steps = [end_day(), file_sar("D", None), end_day()];
    let view = ok_view(play(&s, &token, &id, &steps).await, 3).await;
    assert_eq!(view["status"], ended("money_gone", 3));
    assert_eq!(view["cleared"], json!(["D"]));
}

#[tokio::test]
async fn a_wrong_first_sar_on_day_3_is_money_gone_with_no_extra_day() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let steps = [end_day(), end_day(), file_sar("D", None)];
    let view = ok_view(play(&s, &token, &id, &steps).await, 3).await;
    assert_eq!(view["status"], ended("money_gone", 3));
    assert_eq!(view["sars"], json!([sar(1, 3, "D", "innocent", None)]));
    assert_eq!(txn_ids(&view), txns_through(34));
}

#[tokio::test]
async fn giving_up_ends_the_game_on_that_day() {
    let paths = [
        (vec![give_up()], 1),
        (vec![end_day(), give_up()], 2),
        (vec![end_day(), file_sar("D", None), give_up()], 3),
    ];
    for (steps, day) in paths {
        let s = TestServer::start().await;
        let (token, id) = player_with_game(&s).await;
        // Giving up doesn't move the day on, but it's an action, so the version still goes up.
        let view = ok_view(play(&s, &token, &id, &steps).await, u32::from(day)).await;
        assert_eq!(view["status"], ended("gave_up", day), "day {day}");
        assert_eq!(view["banner"], json!(null));
    }
}

#[tokio::test]
async fn a_sar_on_day_1_is_422_and_stores_nothing() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let refused = act(&s, &token, &id, "\"v0\"", K1, &file_sar("C", None)).await;
    assert_illegal(refused, "no SAR can be filed before day 2; it is day 1").await;
    assert_eq!(action_count(&s), 0);
    // The key stays free.
    let response = act(&s, &token, &id, "\"v0\"", K1, &end_day()).await;
    ok_view(response, 1).await;
}

#[tokio::test]
async fn a_sar_on_a_cleared_client_is_422_and_stores_nothing() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let steps = [end_day(), file_sar("D", None), file_sar("D", None)];
    let refused = play(&s, &token, &id, &steps).await;
    assert_illegal(refused, "client D was cleared by an earlier SAR").await;
    assert_eq!(action_count(&s), 2);
    let response = act(&s, &token, &id, "\"v2\"", &key(3), &file_sar("C", None)).await;
    assert_eq!(ok_view(response, 3).await["status"], caught_just_in_time());
}

#[tokio::test]
async fn a_sar_on_an_unknown_client_is_422_and_stores_nothing() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let refused = play(&s, &token, &id, &[end_day(), file_sar("Z", None)]).await;
    assert_illegal(refused, "there is no client Z").await;
    assert_eq!(action_count(&s), 1);
    let response = act(&s, &token, &id, "\"v1\"", &key(2), &file_sar("C", None)).await;
    assert_eq!(ok_view(response, 2).await["status"], ended("caught", 2));
}

#[tokio::test]
async fn a_sar_or_giving_up_after_the_end_is_422_and_stores_nothing() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let steps = [end_day(), file_sar("C", None), file_sar("A", None)];
    let refused = play(&s, &token, &id, &steps).await;
    assert_illegal(refused, "the game has ended").await;
    let refused = act(&s, &token, &id, "\"v2\"", &key(4), &give_up()).await;
    assert_illegal(refused, "the game has ended").await;
    assert_eq!(action_count(&s), 2);
}

#[tokio::test]
async fn sar_reasons_are_stored_with_the_action() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let steps = [end_day(), file_sar("D", Some(WHY_D)), file_sar("A", None)];
    ok_view(play(&s, &token, &id, &steps).await, 3).await;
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
        r#"{"type":"end_day"}"#,
        r#"{"type":"file_sar","client":"D","reason":"burst of new senders"}"#,
        r#"{"type":"file_sar","client":"A","reason":null}"#,
    ];
    assert_eq!(stored, expected);
}

#[tokio::test]
async fn a_sar_reason_is_shown_on_resume_and_after_a_restart() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let steps = [end_day(), file_sar("D", Some(WHY_D))];
    let view = ok_view(play(&s, &token, &id, &steps).await, 2).await;
    assert_eq!(view["sars"][0]["reason"], json!(WHY_D));
    assert_eq!(get_game(&s, &token, &id).await, view);
    // A restart rebuilds the game from the stored actions.
    let s = s.restart().await;
    assert_eq!(get_game(&s, &token, &id).await, view);
}

#[tokio::test]
async fn a_retried_sar_that_ended_the_game_gets_its_stored_response() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let first = parts(play(&s, &token, &id, &[end_day(), file_sar("C", None)]).await).await;
    assert_eq!((first.0, first.1.as_deref()), (200, Some("\"v2\"")));
    // A double tap's second request, or a retry after a lost response: not "the game has ended".
    for body in [file_sar("C", None), give_up()] {
        let retry = parts(act(&s, &token, &id, "\"v1\"", &key(2), &body).await).await;
        assert_eq!(retry, first);
    }
    assert_eq!(action_count(&s), 2);
}
