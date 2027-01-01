//! Acting on a game (DESIGN.md §6.4): `POST /api/v1/games/{id}/actions`: the `If-Match` and
//! `Idempotency-Key` preconditions, stored responses for retries, `412` with the current view, a
//! double tap, how games go on and end, each `422`, and what an ending stores. Expected values are
//! worked out by hand in `fixtures/scenarios/fixture/EXPECTED.md`.

mod common;

use common::actions::{
    act, actions_path, close, day_kept, days_kept, give_up, key, play, report, start_day, then,
    watch,
};
use common::{START_MS, TestServer, error_body, header, seq_uuid};
use reqwest::Response;
use serde_json::{Value, json};

const START: &str = "/api/v1/scenarios/fixture/games";

const K1: &str = "11111111-1111-4111-8111-111111111111";
const K2: &str = "22222222-2222-4222-8222-222222222222";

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
async fn starting_the_day_returns_the_first_client_with_the_new_etag() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let response = act(&s, &token, &id, "\"v0\"", K1, &start_day()).await;
    assert_eq!(response.status(), 200);
    assert_eq!(header(&response, "etag").as_deref(), Some("\"v1\""));
    assert_eq!(
        header(&response, "content-type").as_deref(),
        Some("application/json")
    );
    let view: Value = response.json().await.unwrap();
    assert_eq!(view["game_id"], json!(id));
    assert_eq!(view["version"], json!(1));
    // EXPECTED.md, "The queue": A is first, with D, B and E behind.
    assert_eq!(
        view["status"],
        json!({ "state": "playing", "day": 1, "weekday": "thursday", "started": true,
                "waiting": 3, "reports_left": 2, "can_report": true })
    );
    assert_eq!(view["client"]["id"], json!("A"));
    assert_eq!(txn_ids(&view), ["t01", "t07"]);
    // Reading the game afterwards gives the same view.
    assert_eq!(get_game(&s, &token, &id).await, view);
}

#[tokio::test]
async fn the_action_is_stored_with_its_key_response_and_time() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    s.clock().advance(5_000);
    let (_, _, body) = parts(act(&s, &token, &id, "\"v0\"", K1, &start_day()).await).await;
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
            r#"{"type":"start_day"}"#.into(),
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
async fn an_action_on_an_ended_game_is_422_and_stores_nothing() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let ended = act(&s, &token, &id, "\"v0\"", K1, &give_up()).await;
    assert_eq!(ended.status(), 200);
    // The current version and a new key pass both preconditions; the rules refuse it.
    let refused = parts(act(&s, &token, &id, "\"v1\"", K2, &start_day()).await).await;
    let body = error_body("illegal_action", "the game has ended");
    assert_eq!(parsed(refused.clone()), (422, None, body));
    assert_eq!(action_count(&s), 1);
    // Nothing was stored for the key, so a retry is refused the same way.
    let again = parts(act(&s, &token, &id, "\"v1\"", K2, &start_day()).await).await;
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
        let response = request.json(&start_day()).send().await.unwrap();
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
        let response = act(&s, &token, &id, "\"v0\"", key, &start_day()).await;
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
    let extra_field = request().json(&json!({ "type": "start_day", "day": 9 }));
    let not_json = request()
        .header("content-type", "application/json")
        .body("start day");
    let no_content_type = request().body(r#"{"type":"start_day"}"#);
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
        .json(&start_day())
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
    let missing = parts(act(&s, &other, "no-such-game", "\"v0\"", K1, &start_day()).await).await;
    let not_mine = parts(act(&s, &other, &id, "\"v0\"", K1, &start_day()).await).await;
    let body = error_body("not_found", "not found");
    assert_eq!(parsed(missing.clone()), (404, None, body));
    assert_eq!(not_mine, missing);
    assert_eq!(action_count(&s), 0);
}

#[tokio::test]
async fn a_retried_key_gets_the_stored_response_and_nothing_is_applied_again() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let first = parts(act(&s, &token, &id, "\"v0\"", K1, &start_day()).await).await;
    assert_eq!((first.0, first.1.as_deref()), (200, Some("\"v1\"")));
    // The same key again: the same status, ETag and bytes, whatever If-Match and body say.
    let give_up = json!({ "type": "give_up" });
    for (tag, body) in [
        ("\"v0\"", start_day()),
        ("\"v7\"", start_day()),
        ("\"v0\"", give_up),
    ] {
        let retry = parts(act(&s, &token, &id, tag, K1, &body).await).await;
        assert_eq!(retry, first);
    }
    assert_eq!(action_count(&s), 1);
    assert_eq!(get_game(&s, &token, &id).await["version"], json!(1));
}

#[tokio::test]
async fn a_retry_after_the_game_moved_on_still_gets_its_own_response() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let first = parts(act(&s, &token, &id, "\"v0\"", K1, &start_day()).await).await;
    let second = parts(act(&s, &token, &id, "\"v1\"", K2, &watch("A")).await).await;
    assert_eq!(second.1.as_deref(), Some("\"v2\""));
    let retry = parts(act(&s, &token, &id, "\"v0\"", K1, &start_day()).await).await;
    assert_eq!(retry, first);
    assert_eq!(action_count(&s), 2);
}

#[tokio::test]
async fn a_key_is_the_same_key_in_any_case() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let upper = "ABCDEFAB-1111-4111-8111-111111111111";
    let first = parts(act(&s, &token, &id, "\"v0\"", upper, &start_day()).await).await;
    let lower = upper.to_lowercase();
    let retry = parts(act(&s, &token, &id, "\"v0\"", &lower, &start_day()).await).await;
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
        act(&s, &token, &id, "\"v0\"", K1, &start_day())
            .await
            .status(),
        200
    );
    // A second player's game (player UUID 3, game UUID 4) may use the same key.
    let other = s.new_player().await;
    let started = s.post(START).bearer_auth(&other).send().await.unwrap();
    assert_eq!(started.status(), 201);
    let theirs = seq_uuid(4);
    let response = act(&s, &other, &theirs, "\"v0\"", K1, &start_day()).await;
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
        act(&s, &token, &id, "\"v0\"", K1, &start_day())
            .await
            .status(),
        200
    );
    let current = get_game(&s, &token, &id).await;
    for tag in ["\"v0\"", "\"v2\"", "W/\"v1\"", "*"] {
        let response = act(&s, &token, &id, tag, K2, &watch("A")).await;
        assert_eq!(response.status(), 412, "If-Match: {tag}");
        let body: Value = response.json().await.unwrap();
        assert_eq!(body["code"], json!("version_mismatch"));
        assert_eq!(body["message"], json!("this game has moved on"));
        assert_eq!(body["game_id"], json!(null));
        let view = &body["current_view"];
        // The game with its day started: version 1, A in front.
        assert_eq!(view["version"], json!(1));
        assert_eq!(view["client"]["id"], json!("A"));
        assert_eq!(*view, current);
    }
    assert_eq!(action_count(&s), 1);
    // Nothing was stored for K2, so it can act once it names the current version.
    assert_eq!(
        act(&s, &token, &id, "\"v1\"", K2, &watch("A"))
            .await
            .status(),
        200
    );
}

#[tokio::test]
async fn a_list_in_if_match_holding_the_current_version_matches() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let response = act(&s, &token, &id, "\"v5\", \"v0\"", K1, &start_day()).await;
    assert_eq!(response.status(), 200);
    assert_eq!(header(&response, "etag").as_deref(), Some("\"v1\""));
}

#[tokio::test]
async fn a_double_tap_applies_once_and_the_second_tap_gets_412() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let body = start_day();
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
    let body = start_day();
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
    let first = parts(act(&s, &token, &id, "\"v0\"", K1, &start_day()).await).await;
    let s = s.restart().await;
    let retry = parts(act(&s, &token, &id, "\"v0\"", K1, &start_day()).await).await;
    assert_eq!(retry, first);
    assert_eq!(action_count(&s), 1);
}

/// An ended status, with its verdict.
fn ended(outcome: &str, last_day: u8) -> Value {
    json!({ "state": "ended", "outcome": outcome, "last_day": last_day,
            "verdict": common::verdict(outcome), "near_miss": null })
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

/// The view after `steps`, played on a new game.
async fn after(steps: &[Value]) -> Value {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let version = u32::try_from(steps.len()).unwrap();
    ok_view(play(&s, &token, &id, steps).await, version).await
}

// ── How a game goes on (EXPECTED.md, "The state machine on the fixture") ────────────────────

#[tokio::test]
async fn a_decision_brings_the_next_client_with_the_last_ones_result() {
    let view = after(&[start_day(), close("A")]).await;
    assert_eq!(view["client"]["id"], json!("D"));
    assert_eq!(view["status"]["waiting"], json!(2));
    assert_eq!(
        view["news"],
        json!(["You closed Test Street Bakery: 1 alert, 1 point."])
    );
    assert_eq!(txn_ids(&view), ["t02", "t06"]);
}

#[tokio::test]
async fn the_last_decision_of_a_day_brings_the_next_day() {
    let view = after(&days_kept(1)).await;
    assert_eq!(
        view["status"],
        json!({ "state": "playing", "day": 2, "weekday": "friday", "started": false,
                "waiting": 4, "reports_left": 2, "can_report": true })
    );
    assert_eq!(view["client"], json!(null));
    assert_eq!(txn_ids(&view), Vec::<String>::new());
}

#[tokio::test]
async fn a_wrong_report_leaves_one_and_none_for_the_rest_of_the_day() {
    let view = after(&[start_day(), report("A")]).await;
    assert_eq!(view["status"]["reports_left"], json!(1));
    assert_eq!(view["status"]["can_report"], json!(false));
}

// ── How it ends ─────────────────────────────────────────────────────────────────────────────

#[tokio::test]
async fn reporting_e_catches_them() {
    let until_e = [start_day(), watch("A"), watch("D"), watch("B")];
    let view = after(&then(until_e.into(), [report("E")])).await;
    assert_eq!(view["status"], ended("caught", 1));
    assert_eq!(view["client"], json!(null));
}

#[tokio::test]
async fn closing_e_ends_the_game() {
    let until_e = [start_day(), watch("A"), watch("D"), watch("B")];
    let view = after(&then(until_e.into(), [close("E")])).await;
    assert_eq!(view["status"], ended("closed_launderer", 1));
}

#[tokio::test]
async fn a_second_wrong_report_is_out_of_reports() {
    let day_1 = [start_day(), report("A"), watch("D"), watch("B"), watch("E")];
    let view = after(&then(day_1.into(), [start_day(), report("D")])).await;
    assert_eq!(view["status"], ended("out_of_reports", 2));
}

#[tokio::test]
async fn keeping_everyone_to_the_end_of_day_4_is_money_gone() {
    let view = after(&days_kept(4)).await;
    assert_eq!(view["status"], ended("money_gone", 4));
}

#[tokio::test]
async fn giving_up_ends_the_game_on_that_day() {
    assert_eq!(after(&[give_up()]).await["status"], ended("gave_up", 1));
    let on_day_2 = after(&then(days_kept(1), [start_day(), give_up()])).await;
    assert_eq!(on_day_2["status"], ended("gave_up", 2));
}

/// The scores stored: (bracket, alerts closed, total).
fn scores(s: &TestServer) -> Vec<(String, u32, u32)> {
    s.db()
        .prepare("SELECT bracket, alerts_closed, total FROM scores")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

/// EXPECTED.md, "Scoring": A closed of the three that came up, E caught on day 2: 633.
#[tokio::test]
async fn the_score_is_stored_with_the_action_that_ends_the_game_and_only_then() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let day_1 = vec![start_day(), close("A"), watch("D"), watch("B"), watch("E")];
    let steps = then(day_1, [start_day(), watch("D")]);
    ok_view(play(&s, &token, &id, &steps).await, 7).await;
    assert_eq!(scores(&s), []);
    let caught = act(&s, &token, &id, "\"v7\"", &key(8), &report("E")).await;
    ok_view(caught, 8).await;
    let bracket = r#"{"kind":"caught","attempt":1,"day":2}"#;
    assert_eq!(scores(&s), [(bracket.to_owned(), 1, 633)]);
}

#[tokio::test]
async fn an_ending_whose_score_cant_be_stored_isnt_stored_either() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    s.db().execute("DROP TABLE scores", []).unwrap();
    let response = act(&s, &token, &id, "\"v0\"", K1, &give_up()).await;
    assert_eq!(response.status(), 500);
    assert_eq!(action_count(&s), 0);
}

// ── Refused: 422, nothing stored, the key stays free ────────────────────────────────────────

/// Plays `before`, then sends `action` at the next version: `422` with `message`, nothing stored,
/// and the same key then works for giving up.
async fn assert_refused(before: &[Value], action: Value, message: &str) {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let n = u32::try_from(before.len()).unwrap();
    if n > 0 {
        ok_view(play(&s, &token, &id, before).await, n).await;
    }
    let tag = format!("\"v{n}\"");
    let refused = act(&s, &token, &id, &tag, &key(n + 1), &action).await;
    let body = error_body("illegal_action", message);
    assert_eq!(parsed(parts(refused).await), (422, None, body));
    assert_eq!(action_count(&s), n);
    let response = act(&s, &token, &id, &tag, &key(n + 1), &give_up()).await;
    ok_view(response, n + 1).await;
}

#[tokio::test]
async fn a_decision_before_the_day_starts_is_422() {
    assert_refused(&[], watch("A"), "the day hasn't started yet").await;
}

#[tokio::test]
async fn starting_a_day_twice_is_422() {
    assert_refused(&[start_day()], start_day(), "the day has already started").await;
}

#[tokio::test]
async fn a_decision_on_anyone_but_the_client_in_front_is_422() {
    for client in ["D", "C", "Z"] {
        let message = format!("client {client} isn't the one in front of you");
        assert_refused(&[start_day()], close(client), &message).await;
    }
}

#[tokio::test]
async fn a_second_report_in_a_day_is_422() {
    let message = "only one report can be filed a day";
    assert_refused(&[start_day(), report("A")], report("D"), message).await;
}

#[tokio::test]
async fn the_old_flows_actions_are_400() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let old = json!({ "type": "end_day", "decisions": [] });
    let response = act(&s, &token, &id, "\"v0\"", K1, &old).await;
    assert_eq!(response.status(), 400);
    assert_eq!(action_count(&s), 0);
}

// ── What's stored ───────────────────────────────────────────────────────────────────────────

#[tokio::test]
async fn a_restart_rebuilds_the_game_from_its_stored_actions() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let steps = [start_day(), close("A"), report("D")];
    let view = ok_view(play(&s, &token, &id, &steps).await, 3).await;
    let stored: Vec<String> = s
        .db()
        .prepare("SELECT action FROM actions ORDER BY seq")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        stored,
        [
            r#"{"type":"start_day"}"#,
            r#"{"type":"decide","client":"A","decision":"close"}"#,
            r#"{"type":"decide","client":"D","decision":"report"}"#,
        ]
    );
    let s = s.restart().await;
    assert_eq!(get_game(&s, &token, &id).await, view);
}

#[tokio::test]
async fn a_retried_report_that_ended_the_game_gets_its_stored_response() {
    let s = TestServer::start().await;
    let (token, id) = player_with_game(&s).await;
    let mut steps = day_kept("ADB");
    steps.push(report("E"));
    let first = parts(play(&s, &token, &id, &steps).await).await;
    assert_eq!((first.0, first.1.as_deref()), (200, Some("\"v5\"")));
    // A double tap's second request, or a retry after a lost response: not "the game has ended".
    for body in [report("E"), give_up()] {
        let retry = parts(act(&s, &token, &id, "\"v4\"", &key(5), &body).await).await;
        assert_eq!(retry, first);
    }
    assert_eq!(action_count(&s), 5);
}
