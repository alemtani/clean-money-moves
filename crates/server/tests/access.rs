//! Guests, signed-in players and testers (DESIGN.md §6.3): which cases each may play and start
//! over, which games count towards the ranking, and test accounts.

mod common;

use common::{
    FIXTURE, Options, TestServer, error_body, fixture_with, practice_fixture, seq_uuid,
    status_and_json,
};
use reqwest::Response;
use serde_json::{Value, json};

const TESTER: &str = "ada@example.com";
const TOKEN: &str = "a-long-random-secret";

/// Case `practice`, which is guided, and case `ranked`, which isn't.
fn two_cases() -> Options {
    let practice = practice_fixture().replacen("\"id\": \"fixture\"", "\"id\": \"practice\"", 1);
    let ranked = fixture_with(|f| f["id"] = json!("ranked"));
    Options::with_files(&[("practice/v1.json", &practice), ("ranked/v1.json", &ranked)])
}

async fn server() -> TestServer {
    TestServer::start_with(Options {
        testers: Some(format!("grace@example.com, {TESTER}")),
        test_token: Some(TOKEN.into()),
        ..two_cases()
    })
    .await
}

async fn start(s: &TestServer, token: &str, case: &str) -> Response {
    s.post(&format!("/api/v1/scenarios/{case}/games"))
        .bearer_auth(token)
        .send()
        .await
        .unwrap()
}

/// The case list as (scenario ID, whether it can be started over).
async fn cases(s: &TestServer, token: &str) -> Vec<(String, bool)> {
    let response = s.get_as("/api/v1/scenarios", token).send().await.unwrap();
    let (status, body) = status_and_json(response).await;
    assert_eq!(status, 200, "{body}");
    let case = |c: &Value| {
        (
            c["scenario_id"].as_str().unwrap().to_owned(),
            c["can_start_over"].as_bool().unwrap(),
        )
    };
    body["cases"].as_array().unwrap().iter().map(case).collect()
}

fn listed(cases: &[(&str, bool)]) -> Vec<(String, bool)> {
    cases.iter().map(|(id, o)| ((*id).to_owned(), *o)).collect()
}

/// Start both cases as `token`'s player, and return whether each game counts.
async fn counting(s: &TestServer, token: &str) -> (bool, bool) {
    let mut counts = Vec::new();
    for case in ["practice", "ranked"] {
        let (status, body) = status_and_json(start(s, token, case).await).await;
        assert_eq!(status, 201, "{body}");
        let id = body["game_id"].as_str().unwrap();
        counts.push(
            s.db()
                .query_row("SELECT counts FROM games WHERE id = ?1", [id], |r| r.get(0))
                .unwrap(),
        );
    }
    (counts[0], counts[1])
}

#[tokio::test]
async fn a_guest_is_offered_practice_only_and_can_start_it_over() {
    let s = server().await;
    let guest = s.new_guest().await;
    assert_eq!(cases(&s, &guest).await, listed(&[("practice", false)]));
    assert_eq!(start(&s, &guest, "practice").await.status(), 201);
    assert_eq!(cases(&s, &guest).await, listed(&[("practice", true)]));
}

#[tokio::test]
async fn a_guest_starting_a_ranked_case_is_asked_to_sign_in() {
    let s = server().await;
    let guest = s.new_guest().await;
    assert_eq!(
        status_and_json(start(&s, &guest, "ranked").await).await,
        (403, error_body("forbidden", "Sign in to play this case."))
    );
    let games: u32 = s
        .db()
        .query_row("SELECT COUNT(*) FROM games", [], |r| r.get(0))
        .unwrap();
    assert_eq!(games, 0);
}

#[tokio::test]
async fn an_unknown_case_is_404_for_a_guest() {
    let s = server().await;
    let guest = s.new_guest().await;
    assert_eq!(start(&s, &guest, "nope").await.status(), 404);
}

#[tokio::test]
async fn a_signed_in_player_plays_every_case_and_starts_over_practice_only() {
    let s = server().await;
    let player = s.new_account(Some("alan@example.com")).await;
    assert_eq!(counting(&s, &player).await, (false, true));
    assert_eq!(
        cases(&s, &player).await,
        listed(&[("practice", true), ("ranked", false)])
    );
}

#[tokio::test]
async fn a_tester_starts_every_case_over_and_none_of_their_games_count() {
    let s = server().await;
    let tester = s.new_account(Some("Ada@Example.com")).await;
    assert_eq!(
        cases(&s, &tester).await,
        listed(&[("practice", false), ("ranked", false)]),
        "nothing to start over yet"
    );
    assert_eq!(counting(&s, &tester).await, (false, false));
    assert_eq!(
        cases(&s, &tester).await,
        listed(&[("practice", true), ("ranked", true)])
    );
}

#[tokio::test]
async fn an_account_without_a_verified_email_is_never_a_tester() {
    let s = server().await;
    let player = s.new_account(None).await;
    assert_eq!(counting(&s, &player).await, (false, true));
}

#[tokio::test]
async fn leaving_the_list_ends_a_testers_powers_but_their_games_still_dont_count() {
    let s = server().await;
    let tester = s.new_account(Some(TESTER)).await;
    assert_eq!(counting(&s, &tester).await, (false, false));
    let s = s.restart_with(Some("grace@example.com"), None).await;
    assert_eq!(
        cases(&s, &tester).await,
        listed(&[("practice", true), ("ranked", false)])
    );
    let counted: u32 = s
        .db()
        .query_row("SELECT COUNT(*) FROM games WHERE counts", [], |r| r.get(0))
        .unwrap();
    assert_eq!(counted, 0);
}

/// Practice is asked of the case's newest version, whichever the guest's game is on.
#[tokio::test]
async fn a_case_guided_since_the_guests_game_is_practice() {
    let guided = practice_fixture().replacen("\"version\": 1", "\"version\": 2", 1);
    let s = TestServer::start_with(Options::with_files(&[
        ("fixture/v1.json", FIXTURE),
        ("fixture/v2.json", &guided),
    ]))
    .await;
    let guest = s.new_guest().await;
    s.seed_game(&common::SeedGame::on_fixture("g-1", &seq_uuid(1), &[]));
    assert_eq!(cases(&s, &guest).await, listed(&[("fixture", true)]));
}

// ── Test accounts ──────────────────────────────────────────────────────────────────────────

async fn send_test_token(s: &TestServer, token: &str) -> Response {
    let body = json!({ "test_token": token });
    let request = s.post("/api/v1/sessions").json(&body);
    request.send().await.unwrap()
}

/// A new test account, and its session's token.
async fn new_test_account(s: &TestServer) -> String {
    let (status, body) = status_and_json(send_test_token(s, TOKEN).await).await;
    assert_eq!(status, 201, "{body}");
    body["token"].as_str().unwrap().to_owned()
}

async fn alias(s: &TestServer, token: &str) -> Value {
    let account = s.get_as("/api/v1/account", token).send().await.unwrap();
    let (status, body) = status_and_json(account).await;
    assert_eq!(status, 200, "{body}");
    body["alias"].clone()
}

#[tokio::test]
async fn a_test_account_is_a_tester() {
    let s = server().await;
    let tester = new_test_account(&s).await;
    assert_eq!(counting(&s, &tester).await, (false, false));
    assert_eq!(
        cases(&s, &tester).await,
        listed(&[("practice", true), ("ranked", true)])
    );
}

#[tokio::test]
async fn each_test_account_has_its_own_name_and_games() {
    let s = server().await;
    let first = new_test_account(&s).await;
    let second = new_test_account(&s).await;
    assert_eq!(alias(&s, &first).await, "test account 1");
    assert_eq!(alias(&s, &second).await, "test account 2");

    let (_, body) = status_and_json(start(&s, &first, "ranked").await).await;
    let game = format!("/api/v1/games/{}", body["game_id"].as_str().unwrap());
    let theirs = s.get_as(&game, &second).send().await.unwrap();
    assert_eq!(theirs.status(), 404);
    assert_eq!(start(&s, &second, "ranked").await.status(), 201);

    let deleted = s.delete(&game).bearer_auth(&first).send().await.unwrap();
    assert_eq!(deleted.status(), 204);
    assert_eq!(
        cases(&s, &second).await,
        listed(&[("practice", false), ("ranked", true)]),
        "starting over leaves the other's game alone"
    );
}

#[tokio::test]
async fn the_test_token_isnt_a_session() {
    let s = server().await;
    new_test_account(&s).await;
    let response = s.get_as("/api/v1/scenarios", TOKEN).send().await.unwrap();
    assert_eq!(response.status(), 401);
}

#[tokio::test]
async fn a_wrong_test_token_is_refused_the_same_whether_or_not_one_is_set() {
    let s = server().await;
    let refused = (
        400,
        error_body(
            "sign_in_refused",
            "That sign-in didn't go through, try again.",
        ),
    );
    let wrong = send_test_token(&s, "a-guess").await;
    assert_eq!(status_and_json(wrong).await, refused);
    let s = s.restart_with(None, None).await;
    for token in ["a-guess", TOKEN, ""] {
        let response = send_test_token(&s, token).await;
        assert_eq!(status_and_json(response).await, refused, "{token:?}");
    }
    let players: u32 = s
        .db()
        .query_row("SELECT COUNT(*) FROM players", [], |r| r.get(0))
        .unwrap();
    assert_eq!(players, 0);
}

#[tokio::test]
async fn a_restart_clears_test_accounts_and_nobody_elses() {
    let s = server().await;
    let player = s.new_player().await;
    counting(&s, &player).await;
    let tester = new_test_account(&s).await;
    counting(&s, &tester).await;

    // The one account an earlier server kept, whose session token was the test token itself.
    s.db()
        .execute_batch(
            "INSERT INTO players VALUES ('test-account', 0);
             INSERT INTO accounts VALUES ('test-account', 'test-account', NULL, 'test account', 0);",
        )
        .unwrap();
    s.db()
        .execute(
            "INSERT INTO sessions VALUES (?1, 'test-account', ?2, ?2)",
            rusqlite::params![server::auth::token_hash(TOKEN), common::START_MS],
        )
        .unwrap();

    let s = s.restart().await;
    for old in [&tester, TOKEN] {
        let response = s.get_as("/api/v1/scenarios", old).send().await.unwrap();
        assert_eq!(response.status(), 401, "{old}");
    }
    assert_eq!(
        cases(&s, &player).await,
        listed(&[("practice", true), ("ranked", false)])
    );
    let games: u32 = s
        .db()
        .query_row("SELECT COUNT(*) FROM games", [], |r| r.get(0))
        .unwrap();
    assert_eq!(games, 2, "the player's two");
    let next = new_test_account(&s).await;
    assert_eq!(alias(&s, &next).await, "test account 1");
}
