//! `GET /metrics` on its own port: how many players start and finish practice and the ranked cases,
//! and how many sign in. The server has two cases: `fixture`, ranked, and `practice`, guided.

mod common;

use std::collections::BTreeMap;

use common::actions::{act, close, days_kept, give_up, key, report, start_day, then, watch};
use common::google::{GoogleStub, REDIRECT, VERIFIER};
use common::{FIXTURE, Options, TestServer, fixture_with, header, practice_fixture};
use serde_json::{Value, json};

const TESTER: &str = "ada@example.com";
const TEST_TOKEN: &str = "test-token";
const DAY_MS: i64 = 24 * 60 * 60 * 1000;

fn practice_case() -> String {
    practice_fixture().replacen("\"id\": \"fixture\"", "\"id\": \"practice\"", 1)
}

async fn server() -> TestServer {
    TestServer::start_with(options()).await
}

fn options() -> Options {
    Options {
        testers: Some(TESTER.into()),
        test_token: Some(TEST_TOKEN.into()),
        scenarios: vec![
            ("fixture/v1.json".into(), FIXTURE.into()),
            ("practice/v1.json".into(), practice_case()),
        ],
        ..Options::default()
    }
}

/// Start the player's game on `case`; its ID.
async fn start(s: &TestServer, token: &str, case: &str) -> String {
    let response = s
        .post(&format!("/api/v1/scenarios/{case}/games"))
        .bearer_auth(token)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 201);
    let body: Value = response.json().await.unwrap();
    body["game_id"].as_str().unwrap().to_owned()
}

/// Send `actions` to game `id`, which is at version `from`.
async fn play(s: &TestServer, token: &str, id: &str, from: u32, actions: &[Value]) {
    for (version, action) in (from..).zip(actions) {
        let tag = format!("\"v{version}\"");
        let response = act(s, token, id, &tag, &key(version + 1), action).await;
        assert_eq!(response.status(), 200);
    }
}

/// `guide.json`'s first day (EXPECTED.md, "Guided practice").
fn guided_day_1() -> Vec<Value> {
    vec![start_day(), close("A"), close("D"), close("B"), watch("E")]
}

/// The rest of it: C closed and E reported on day 3.
fn guided_days_2_and_3() -> Vec<Value> {
    vec![
        start_day(),
        watch("E"),
        close("C"),
        start_day(),
        report("E"),
    ]
}

/// Day 1 up to E, who is caught.
fn caught_on_day_1() -> Vec<Value> {
    vec![start_day(), watch("A"), watch("D"), watch("B"), report("E")]
}

/// Each step's count: (all time, the last 7 days).
async fn players(s: &TestServer) -> BTreeMap<String, (u32, u32)> {
    let text = s.metrics().await.text().await.unwrap();
    let count = |step: &str, window: &str| {
        let series = format!("game_players{{step=\"{step}\",window=\"{window}\"}} ");
        let line = text.lines().find_map(|l| l.strip_prefix(&series));
        line.unwrap_or_else(|| panic!("no {series} in {text}"))
            .parse()
            .unwrap()
    };
    [
        "practice_started",
        "practice_finished",
        "signed_in",
        "ranked_started",
        "ranked_finished",
    ]
    .into_iter()
    .map(|step| (step.to_owned(), (count(step, "all"), count(step, "7d"))))
    .collect()
}

/// The counts, the same all time and in the last 7 days.
fn counts(
    practice_started: u32,
    practice_finished: u32,
    signed_in: u32,
    ranked_started: u32,
    ranked_finished: u32,
) -> BTreeMap<String, (u32, u32)> {
    [
        ("practice_started", practice_started),
        ("practice_finished", practice_finished),
        ("signed_in", signed_in),
        ("ranked_started", ranked_started),
        ("ranked_finished", ranked_finished),
    ]
    .map(|(step, n)| (step.to_owned(), (n, n)))
    .into()
}

#[tokio::test]
async fn with_no_players_every_count_is_there_and_0() {
    let s = server().await;
    let response = s.metrics().await;
    assert_eq!(response.status(), 200);
    assert_eq!(
        header(&response, "content-type").unwrap(),
        "text/plain; version=0.0.4"
    );
    let text = response.text().await.unwrap();
    let expected = "\
# HELP game_players Players who reached each step, without testers.
# TYPE game_players gauge
game_players{step=\"practice_finished\",window=\"7d\"} 0
game_players{step=\"practice_finished\",window=\"all\"} 0
game_players{step=\"practice_started\",window=\"7d\"} 0
game_players{step=\"practice_started\",window=\"all\"} 0
game_players{step=\"ranked_finished\",window=\"7d\"} 0
game_players{step=\"ranked_finished\",window=\"all\"} 0
game_players{step=\"ranked_started\",window=\"7d\"} 0
game_players{step=\"ranked_started\",window=\"all\"} 0
game_players{step=\"signed_in\",window=\"7d\"} 0
game_players{step=\"signed_in\",window=\"all\"} 0
";
    assert!(text.contains(expected), "{text}");
}

#[tokio::test]
async fn the_players_port_has_no_metrics() {
    let s = server().await;
    assert_eq!(s.get("/metrics").send().await.unwrap().status(), 404);
}

#[tokio::test]
async fn practice_starts_with_the_first_day_ended_not_with_the_game() {
    let s = server().await;
    let guest = s.new_guest().await;
    let id = start(&s, &guest, "practice").await;
    assert_eq!(players(&s).await, counts(0, 0, 0, 0, 0));
    play(&s, &guest, &id, 0, &guided_day_1()[..4]).await;
    assert_eq!(players(&s).await, counts(0, 0, 0, 0, 0));
    play(&s, &guest, &id, 4, &guided_day_1()[4..]).await;
    assert_eq!(players(&s).await, counts(1, 0, 0, 0, 0));
    play(&s, &guest, &id, 5, &guided_days_2_and_3()).await;
    assert_eq!(players(&s).await, counts(1, 1, 0, 0, 0));
}

#[tokio::test]
async fn a_ranked_case_is_counted_apart_from_practice() {
    let s = server().await;
    let player = s.new_player().await;
    let id = start(&s, &player, "fixture").await;
    play(&s, &player, &id, 0, &days_kept(1)).await;
    assert_eq!(players(&s).await, counts(0, 0, 1, 1, 0));
    let until_e = [start_day(), watch("A"), watch("D"), report("E")];
    play(&s, &player, &id, 5, &until_e).await;
    assert_eq!(players(&s).await, counts(0, 0, 1, 1, 1));
}

/// A catch on day 1 ends that day too.
#[tokio::test]
async fn a_game_that_ends_on_its_first_day_is_started_and_finished() {
    let s = server().await;
    let player = s.new_player().await;
    let id = start(&s, &player, "fixture").await;
    play(&s, &player, &id, 0, &caught_on_day_1()).await;
    assert_eq!(players(&s).await, counts(0, 0, 1, 1, 1));
}

#[tokio::test]
async fn giving_up_is_not_finishing() {
    let s = server().await;
    let player = s.new_player().await;
    let id = start(&s, &player, "fixture").await;
    play(&s, &player, &id, 0, &then(days_kept(1), [give_up()])).await;
    assert_eq!(players(&s).await, counts(0, 0, 1, 1, 0));
}

#[tokio::test]
async fn giving_up_during_the_first_day_is_not_starting() {
    let s = server().await;
    let player = s.new_player().await;
    let id = start(&s, &player, "fixture").await;
    play(&s, &player, &id, 0, &[start_day(), watch("A"), give_up()]).await;
    assert_eq!(players(&s).await, counts(0, 0, 1, 0, 0));
}

#[tokio::test]
async fn a_player_of_two_ranked_cases_counts_once() {
    let second = fixture_with(|f| f["id"] = json!("second"));
    let mut options = options();
    options.scenarios.push(("second/v1.json".into(), second));
    let s = TestServer::start_with(options).await;
    let player = s.new_player().await;
    for case in ["fixture", "second"] {
        let id = start(&s, &player, case).await;
        play(&s, &player, &id, 0, &caught_on_day_1()).await;
    }
    assert_eq!(players(&s).await, counts(0, 0, 1, 1, 1));
}

#[tokio::test]
async fn testers_and_test_accounts_are_left_out() {
    let s = server().await;
    let tester = s.new_account(Some(TESTER)).await;
    let response = s
        .post("/api/v1/sessions")
        .json(&json!({ "test_token": TEST_TOKEN }))
        .send()
        .await
        .unwrap();
    let body: Value = response.json().await.unwrap();
    let test_account = body["token"].as_str().unwrap().to_owned();
    for token in [tester, test_account] {
        let id = start(&s, &token, "fixture").await;
        play(&s, &token, &id, 0, &caught_on_day_1()).await;
    }
    assert_eq!(players(&s).await, counts(0, 0, 0, 0, 0));
}

#[tokio::test]
async fn a_new_testers_earlier_games_leave_the_counts() {
    let s = server().await;
    let player = s.new_account(Some("grace@example.com")).await;
    let id = start(&s, &player, "fixture").await;
    play(&s, &player, &id, 0, &days_kept(1)).await;
    assert_eq!(players(&s).await, counts(0, 0, 1, 1, 0));
    let s = s.restart_with(Some("grace@example.com"), None).await;
    assert_eq!(players(&s).await, counts(0, 0, 0, 0, 0));
}

/// The guest's practice moves to the account, so the player still counts once.
#[tokio::test]
async fn signing_in_keeps_the_guests_practice() {
    let google = GoogleStub::start().await;
    google.account("code-1", "ada", "grace@example.com");
    let s = TestServer::start_with(Options {
        google: Some(google.url().to_owned()),
        ..options()
    })
    .await;
    let guest = s.new_guest().await;
    let id = start(&s, &guest, "practice").await;
    play(
        &s,
        &guest,
        &id,
        0,
        &then(guided_day_1(), guided_days_2_and_3()),
    )
    .await;
    let response = s
        .post("/api/v1/sessions")
        .bearer_auth(&guest)
        .json(&json!({ "code": "code-1", "code_verifier": VERIFIER, "redirect_uri": REDIRECT }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 201);
    assert_eq!(players(&s).await, counts(1, 1, 1, 0, 0));
}

/// Signed in and started on day 0, finished on day 1.
#[tokio::test]
async fn the_last_7_days_count_from_when_each_step_was_reached() {
    let s = server().await;
    let player = s.new_player().await;
    let id = start(&s, &player, "fixture").await;
    play(&s, &player, &id, 0, &days_kept(1)).await;
    s.clock().advance(DAY_MS);
    let until_e = [start_day(), watch("A"), watch("D"), report("E")];
    play(&s, &player, &id, 5, &until_e).await;

    s.clock().advance(6 * DAY_MS - 1);
    assert_eq!(players(&s).await, counts(0, 0, 1, 1, 1));
    // Exactly 7 days after signing in and starting.
    s.clock().advance(1);
    let mut expected = counts(0, 0, 1, 1, 1);
    expected.insert("signed_in".into(), (1, 0));
    expected.insert("ranked_started".into(), (1, 0));
    assert_eq!(players(&s).await, expected);
    s.clock().advance(DAY_MS);
    expected.insert("ranked_finished".into(), (1, 0));
    assert_eq!(players(&s).await, expected);
}
