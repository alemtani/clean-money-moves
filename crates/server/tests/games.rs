//! Starting and reading games (DESIGN.md §6.3–6.5): `POST /api/v1/scenarios/{id}/games` and
//! `GET /api/v1/games/{id}`, with ownership, `ETag` and `If-None-Match`, and resume by replay.
//! Expected values are worked out by hand in `fixtures/scenarios/fixture/EXPECTED.md`.

mod common;

use common::actions::{act, end_day, key};
use common::{
    FIXTURE, Options, START_MS, SeedGame, TestServer, fixture_with, header, seq_uuid, txns_through,
};
use reqwest::Response;
use serde_json::{Value, json};

const START: &str = "/api/v1/scenarios/fixture/games";

fn game_path(id: &str) -> String {
    format!("/api/v1/games/{id}")
}

async fn start(s: &TestServer, token: &str) -> Response {
    s.post(START).bearer_auth(token).send().await.unwrap()
}

async fn get_game(s: &TestServer, token: &str, id: &str) -> Response {
    s.get_as(&game_path(id), token).send().await.unwrap()
}

fn ids(items: &Value, key: &str) -> Vec<String> {
    items
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item[key].as_str().unwrap().to_owned())
        .collect()
}

fn not_found() -> Value {
    json!({ "code": "not_found", "message": "not found", "game_id": null, "current_view": null })
}

#[tokio::test]
async fn starting_a_game_returns_201_with_its_location_etag_and_day_2() {
    let s = TestServer::start().await;
    let token = s.new_player().await;
    let response = start(&s, &token).await;
    assert_eq!(response.status(), 201);
    // Player 1 is UUID 1, so the game is UUID 2.
    let id = seq_uuid(2);
    assert_eq!(header(&response, "location"), Some(game_path(&id)));
    assert_eq!(header(&response, "etag").as_deref(), Some("\"v0\""));
    let body: Value = response.json().await.unwrap();
    assert_eq!(body["game_id"], json!(id));
    let view = &body["view"];
    assert_eq!(view["game_id"], json!(id));
    assert_eq!(view["version"], json!(0));
    assert_eq!(
        view["case"],
        json!({
            "scenario_id": "fixture",
            "title": "Five on Fixture Street",
            "bank_name": "Fixture Bank",
            "country": "United Kingdom",
            "home_currency": "GBP",
            "briefing": "Word is that one of your five clients is moving money for a syndicate. Find them before the money's gone."
        })
    );
    // EXPECTED.md: the game opens at the end of day 2, a Friday, with 2 SARs and every client
    // open.
    assert_eq!(
        view["status"],
        json!({ "state": "playing", "day": 2, "weekday": "friday", "sars_left": 2 })
    );
    assert_eq!(view["sars"], json!([]));
    assert_eq!(view["resolved"], json!([]));
    assert_eq!(view["banner"], json!(null));
    assert_eq!(ids(&view["clients"], "id"), ["A", "B", "C", "D", "E"]);
    // Days 1 and 2 only, and the 13 external accounts seen in them.
    assert_eq!(ids(&view["transactions"], "id"), txns_through(18));
    assert_eq!(view["counterparties"].as_array().unwrap().len(), 13);
    // Each client's KYC card: D's, as in EXPECTED.md "Client cards".
    assert_eq!(
        view["clients"][3]["expected"],
        json!({
            "daily_in": 500.0, "daily_out": 350.0, "formats": ["wire", "credit_card"],
            "counterparties": "Tour operators in Australia, a card settlement company, and schools booking group trips.",
            "source_of_funds": "Holiday bookings paid by card, and school trips paid by bank transfer."
        })
    );
}

#[tokio::test]
async fn a_case_whose_laundering_starts_on_day_3_opens_on_day_3() {
    // E's laundering from t21 on (EXPECTED.md, "Opening later").
    let late = fixture_with(|f| {
        f["answer"]["laundering_txns"] = json!(["t21", "t22", "t29", "t30", "t36"]);
    });
    let s = TestServer::start_with(Options::with_files(&[("fixture/v1.json", &late)])).await;
    let token = s.new_player().await;
    let response = start(&s, &token).await;
    assert_eq!(header(&response, "etag").as_deref(), Some("\"v0\""));
    let body: Value = response.json().await.unwrap();
    let view = &body["view"];
    assert_eq!(view["status"]["day"], json!(3));
    assert_eq!(ids(&view["transactions"], "id"), txns_through(28));

    // The first End day, sent against version 0, moves it to day 4 at version 1.
    let ended = act(&s, &token, &seq_uuid(2), "\"v0\"", &key(1), &end_day()).await;
    assert_eq!(ended.status(), 200);
    assert_eq!(header(&ended, "etag").as_deref(), Some("\"v1\""));
    let view: Value = ended.json().await.unwrap();
    assert_eq!(view["status"]["day"], json!(4));

    // Read back, it's replayed from the same opening day.
    let resumed: Value = get_game(&s, &token, &seq_uuid(2))
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(resumed, view);
}

#[tokio::test]
async fn a_new_game_is_stored_pinned_to_the_current_version() {
    let v2 = fixture_with(|f| f["version"] = json!(2));
    let s = TestServer::start_with(Options::with_files(&[
        ("fixture/v1.json", FIXTURE),
        ("fixture/v2.json", &v2),
    ]))
    .await;
    let token = s.new_player().await;
    assert_eq!(start(&s, &token).await.status(), 201);
    let row: (String, String, String, u32, i64, i64) = s
        .db()
        .query_row(
            "SELECT id, player_id, scenario_id, scenario_version, created_at, last_action_at FROM games",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )
        .unwrap();
    assert_eq!(
        row,
        (
            seq_uuid(2),
            seq_uuid(1),
            "fixture".into(),
            2,
            START_MS,
            START_MS
        )
    );
}

#[tokio::test]
async fn starting_a_case_twice_is_409_with_the_existing_game() {
    let s = TestServer::start().await;
    let token = s.new_player().await;
    assert_eq!(start(&s, &token).await.status(), 201);
    let again = start(&s, &token).await;
    assert_eq!(again.status(), 409);
    assert_eq!(
        again.json::<Value>().await.unwrap(),
        json!({
            "code": "game_exists",
            "message": "you already have a game on this case",
            "game_id": seq_uuid(2),
            "current_view": null
        })
    );
    let games: i64 = s
        .db()
        .query_row("SELECT COUNT(*) FROM games", [], |r| r.get(0))
        .unwrap();
    assert_eq!(games, 1);
}

#[tokio::test]
async fn an_ended_game_still_blocks_a_restart_of_the_case() {
    let s = TestServer::start().await;
    let token = s.new_player().await;
    s.seed_game(&SeedGame::on_fixture(
        "g-1",
        &seq_uuid(1),
        &[r#"{"type":"give_up"}"#],
    ));
    let again = start(&s, &token).await;
    assert_eq!(again.status(), 409);
    assert_eq!(
        again.json::<Value>().await.unwrap()["game_id"],
        json!("g-1")
    );
}

#[tokio::test]
async fn each_player_gets_their_own_game_on_a_case() {
    let s = TestServer::start().await;
    let first = s.new_player().await; // UUID 1
    assert_eq!(start(&s, &first).await.status(), 201); // UUID 2
    let second = s.new_player().await; // UUID 3
    let response = start(&s, &second).await;
    assert_eq!(response.status(), 201);
    assert_eq!(header(&response, "location"), Some(game_path(&seq_uuid(4))));
}

#[tokio::test]
async fn an_unknown_scenario_is_404_and_stores_nothing() {
    let s = TestServer::start().await;
    let token = s.new_player().await;
    for path in [
        "/api/v1/scenarios/fixturf/games",
        "/api/v1/scenarios/28/games",
    ] {
        let response = s.post(path).bearer_auth(&token).send().await.unwrap();
        assert_eq!(response.status(), 404, "{path}");
        assert_eq!(response.json::<Value>().await.unwrap(), not_found());
    }
    let games: i64 = s
        .db()
        .query_row("SELECT COUNT(*) FROM games", [], |r| r.get(0))
        .unwrap();
    assert_eq!(games, 0);
}

#[tokio::test]
async fn both_endpoints_need_a_player_token() {
    let s = TestServer::start().await;
    let token = s.new_player().await;
    start(&s, &token).await;
    let unauthorized = [
        s.post(START).send().await.unwrap(),
        s.post("/api/v1/scenarios/nope/games").send().await.unwrap(),
        s.get(&game_path(&seq_uuid(2))).send().await.unwrap(),
        s.get_as(&game_path(&seq_uuid(2)), "not-a-token")
            .send()
            .await
            .unwrap(),
    ];
    for response in unauthorized {
        assert_eq!(response.status(), 401);
    }
}

#[tokio::test]
async fn reading_a_new_game_returns_the_view_it_started_with() {
    let s = TestServer::start().await;
    let token = s.new_player().await;
    let started: Value = start(&s, &token).await.json().await.unwrap();
    let response = get_game(&s, &token, &seq_uuid(2)).await;
    assert_eq!(response.status(), 200);
    assert_eq!(header(&response, "etag").as_deref(), Some("\"v0\""));
    assert_eq!(response.json::<Value>().await.unwrap(), started["view"]);
}

#[tokio::test]
async fn reading_a_game_replays_its_stored_actions() {
    let s = TestServer::start().await;
    let token = s.new_player().await;
    // EXPECTED.md: a SAR on C at the end of day 2 leaves the game on day 3 (Saturday), with the
    // banner "C innocent", 1 SAR left, and A, B, D, E open.
    let actions = [
        r#"{"type":"end_day","decisions":[{"client":"C","decision":"sar","reason":"burst of senders"}]}"#,
    ];
    s.seed_game(&SeedGame::on_fixture("g-1", &seq_uuid(1), &actions));
    let response = get_game(&s, &token, "g-1").await;
    assert_eq!(response.status(), 200);
    assert_eq!(header(&response, "etag").as_deref(), Some("\"v1\""));
    let view: Value = response.json().await.unwrap();
    assert_eq!(view["game_id"], json!("g-1"));
    assert_eq!(view["version"], json!(1));
    assert_eq!(
        view["status"],
        json!({ "state": "playing", "day": 3, "weekday": "saturday", "sars_left": 1 })
    );
    assert_eq!(ids(&view["clients"], "id"), ["A", "B", "D", "E"]);
    assert_eq!(
        view["sars"],
        json!([{ "index": 1, "day": 2, "client": "C", "result": "innocent", "reason": "burst of senders" }])
    );
    assert_eq!(ids(&view["resolved"], "client"), ["C"]);
    assert_eq!(
        view["banner"],
        json!({ "result": "innocent",
                "text": "Your SAR on Testmoor Athletic FC came back clean." })
    );
    // C's t10–t13 and t26 aren't in the view.
    let mut expected = txns_through(28);
    expected.retain(|t| !["t10", "t11", "t12", "t13", "t26"].contains(&t.as_str()));
    assert_eq!(ids(&view["transactions"], "id"), expected);
}

#[tokio::test]
async fn reading_an_ended_game_shows_how_it_ended() {
    let s = TestServer::start().await;
    let token = s.new_player().await;
    // EXPECTED.md: three end days take the fixture past day 4, its last day: the money's gone.
    s.seed_game(&SeedGame::on_fixture(
        "g-1",
        &seq_uuid(1),
        &[r#"{"type":"end_day","decisions":[]}"#; 3],
    ));
    let response = get_game(&s, &token, "g-1").await;
    assert_eq!(response.status(), 200);
    assert_eq!(header(&response, "etag").as_deref(), Some("\"v3\""));
    let view: Value = response.json().await.unwrap();
    assert_eq!(view["status"]["state"], json!("ended"));
    assert_eq!(view["status"]["outcome"], json!("money_gone"));
    assert_eq!(view["status"]["last_day"], json!(4));
    assert_eq!(ids(&view["transactions"], "id"), txns_through(35));
}

#[tokio::test]
async fn an_unchanged_game_is_304_on_if_none_match() {
    let s = TestServer::start().await;
    let token = s.new_player().await;
    let one: &[&str] = &[r#"{"type":"end_day","decisions":[]}"#];
    s.seed_game(&SeedGame::on_fixture("g-1", &seq_uuid(1), one));
    for tag in [
        "\"v1\"",
        "W/\"v1\"",
        "\"v0\", \"v1\"",
        "\"v7\",W/\"v1\"",
        "*",
    ] {
        let response = s
            .get_as(&game_path("g-1"), &token)
            .header("if-none-match", tag)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 304, "{tag}");
        assert_eq!(
            header(&response, "etag").as_deref(),
            Some("\"v1\""),
            "{tag}"
        );
        assert!(response.bytes().await.unwrap().is_empty(), "{tag}");
    }
}

#[tokio::test]
async fn a_changed_game_is_200_on_if_none_match() {
    let s = TestServer::start().await;
    let token = s.new_player().await;
    let one: &[&str] = &[r#"{"type":"end_day","decisions":[]}"#];
    s.seed_game(&SeedGame::on_fixture("g-1", &seq_uuid(1), one));
    for tag in ["\"v0\"", "W/\"v0\"", "\"v10\"", "\"v1", "v1", "\"V1\"", ""] {
        let response = s
            .get_as(&game_path("g-1"), &token)
            .header("if-none-match", tag)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 200, "{tag:?}");
        assert_eq!(
            header(&response, "etag").as_deref(),
            Some("\"v1\""),
            "{tag:?}"
        );
        let view: Value = response.json().await.unwrap();
        assert_eq!(view["version"], json!(1), "{tag:?}");
    }
}

#[tokio::test]
async fn someone_elses_game_looks_the_same_as_a_missing_one() {
    let s = TestServer::start().await;
    let owner = s.new_player().await;
    let other = s.new_player().await;
    start(&s, &owner).await; // the game is UUID 3: players are UUIDs 1 and 2
    let theirs = get_game(&s, &other, &seq_uuid(3)).await;
    let missing = get_game(&s, &other, &seq_uuid(99)).await;
    assert_eq!(theirs.status(), 404);
    assert_eq!(missing.status(), 404);
    let (theirs, missing): (Value, Value) =
        (theirs.json().await.unwrap(), missing.json().await.unwrap());
    assert_eq!(theirs, not_found());
    assert_eq!(missing, not_found());
    // The owner still reads it.
    assert_eq!(get_game(&s, &owner, &seq_uuid(3)).await.status(), 200);
}

#[tokio::test]
async fn a_game_resumes_after_a_restart() {
    let s = TestServer::start().await;
    let token = s.new_player().await;
    let started: Value = start(&s, &token).await.json().await.unwrap();
    let s = s.restart().await;
    let response = get_game(&s, &token, &seq_uuid(2)).await;
    assert_eq!(response.status(), 200);
    assert_eq!(header(&response, "etag").as_deref(), Some("\"v0\""));
    assert_eq!(response.json::<Value>().await.unwrap(), started["view"]);
    // And the case is still taken.
    assert_eq!(start(&s, &token).await.status(), 409);
}

#[tokio::test]
async fn a_game_on_an_older_version_resumes_on_that_version() {
    let v2 = fixture_with(|f| {
        f["version"] = json!(2);
        f["case"]["title"] = json!("Five on Fixture Street, again");
    });
    let s = TestServer::start().await;
    let token = s.new_player().await;
    start(&s, &token).await;
    s.write_scenario("fixture/v2.json", &v2);
    let s = s.restart().await;
    let view: Value = get_game(&s, &token, &seq_uuid(2))
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(view["case"]["title"], json!("Five on Fixture Street"));
}

#[tokio::test]
async fn a_stored_game_that_no_longer_replays_is_a_server_error() {
    let s = TestServer::start().await;
    let token = s.new_player().await;
    // The second give-up is rejected: the game has ended. Only a hand edit stores that.
    let actions = [r#"{"type":"give_up"}"#, r#"{"type":"give_up"}"#];
    s.seed_game(&SeedGame::on_fixture("g-1", &seq_uuid(1), &actions));
    let response = get_game(&s, &token, "g-1").await;
    assert_eq!(response.status(), 500);
    assert_eq!(
        response.json::<Value>().await.unwrap(),
        json!({ "code": "internal", "message": "internal error", "game_id": null, "current_view": null })
    );
}

#[tokio::test]
async fn a_database_failure_while_reading_a_game_is_a_server_error() {
    let s = TestServer::start().await;
    let token = s.new_player().await;
    start(&s, &token).await;
    s.db().execute("DROP TABLE actions", []).unwrap();
    let response = get_game(&s, &token, &seq_uuid(2)).await;
    assert_eq!(response.status(), 500);
    assert_eq!(
        response.json::<Value>().await.unwrap(),
        json!({ "code": "internal", "message": "internal error", "game_id": null, "current_view": null })
    );
}

/// A matching `If-None-Match` is answered from the stored version alone: the game isn't loaded
/// or replayed. The probe is a stored game that doesn't replay (a hand edit), which is a `500`
/// whenever it's replayed: two actions, so version 2.
#[tokio::test]
async fn a_matching_if_none_match_is_answered_without_replaying_the_game() {
    let s = TestServer::start().await;
    let token = s.new_player().await;
    let actions = [r#"{"type":"give_up"}"#, r#"{"type":"give_up"}"#];
    s.seed_game(&SeedGame::on_fixture("g-1", &seq_uuid(1), &actions));
    let read = |tag: &'static str| {
        s.get_as(&game_path("g-1"), &token)
            .header("if-none-match", tag)
            .send()
    };
    let unchanged = read("\"v2\"").await.unwrap();
    assert_eq!(unchanged.status(), 304);
    assert_eq!(header(&unchanged, "etag").as_deref(), Some("\"v2\""));
    // A tag that doesn't match falls through to the full read, which replays.
    assert_eq!(read("\"v1\"").await.unwrap().status(), 500);
}

/// The cheap `If-None-Match` check still checks ownership: `*` matches any version, but not a
/// game that isn't yours.
#[tokio::test]
async fn if_none_match_on_someone_elses_game_is_404() {
    let s = TestServer::start().await;
    let owner = s.new_player().await;
    let other = s.new_player().await;
    start(&s, &owner).await; // the game is UUID 3: players are UUIDs 1 and 2
    for id in [seq_uuid(3), seq_uuid(99)] {
        for tag in ["*", "\"v0\""] {
            let response = s
                .get_as(&game_path(&id), &other)
                .header("if-none-match", tag)
                .send()
                .await
                .unwrap();
            assert_eq!(response.status(), 404, "{id} {tag}");
            assert_eq!(response.json::<Value>().await.unwrap(), not_found());
        }
    }
}

/// A game started on the newest of several loaded versions resumes on that version, not an
/// older one.
#[tokio::test]
async fn a_game_on_the_newest_version_resumes_on_that_version() {
    let v2 = fixture_with(|f| {
        f["version"] = json!(2);
        f["case"]["title"] = json!("Five on Fixture Street, again");
    });
    let s = TestServer::start_with(Options::with_files(&[
        ("fixture/v1.json", FIXTURE),
        ("fixture/v2.json", &v2),
    ]))
    .await;
    let token = s.new_player().await;
    start(&s, &token).await;
    let view: Value = get_game(&s, &token, &seq_uuid(2))
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(
        view["case"]["title"],
        json!("Five on Fixture Street, again")
    );
}
