//! Signing in with Google and out again, and what becomes of a guest's games (DESIGN.md §6.3).
//! Google is a stub (`common/google.rs`).

mod common;

use common::google::{Answer, CLIENT_ID, CLIENT_SECRET, GoogleStub, REDIRECT, VERIFIER, claims};
use common::{Options, START_MS, SeedGame, TestServer, fixture_with, practice_fixture, seq_uuid};
use reqwest::Response;
use serde_json::{Value, json};

const ADA: &str = "110000000000000000001";
const GRACE: &str = "110000000000000000002";

/// The fixture is practice, so a guest can play it.
async fn server() -> (TestServer, GoogleStub) {
    let google = GoogleStub::start().await;
    let s = TestServer::start_with(Options {
        scenarios: vec![("fixture/v1.json".into(), practice_fixture())],
        ..Options::with_google(google.url())
    })
    .await;
    (s, google)
}

fn code_body(code: &str) -> Value {
    json!({ "code": code, "code_verifier": VERIFIER, "redirect_uri": REDIRECT })
}

/// Send `code` to sign in, from the session holding `token` if there is one.
async fn send_code(s: &TestServer, token: Option<&str>, code: &str) -> Response {
    let mut request = s.post("/api/v1/sessions").json(&code_body(code));
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    request.send().await.unwrap()
}

/// Sign in with `code` and return the new session's token.
async fn sign_in(s: &TestServer, token: Option<&str>, code: &str) -> String {
    let response = send_code(s, token, code).await;
    assert_eq!(response.status(), 201);
    let body: Value = response.json().await.unwrap();
    body["token"].as_str().unwrap().to_owned()
}

/// The status of an ordinary request with `token`.
async fn status_of(s: &TestServer, token: &str) -> u16 {
    let response = s.get_as("/api/v1/scenarios", token).send().await.unwrap();
    response.status().as_u16()
}

/// The game `token`'s player has on the fixture, from the case list.
async fn game_of(s: &TestServer, token: &str) -> Option<String> {
    let response = s.get_as("/api/v1/scenarios", token).send().await.unwrap();
    let list: Value = response.json().await.unwrap();
    let case = &list["cases"].as_array().unwrap()[0];
    case["game_id"].as_str().map(str::to_owned)
}

async fn start_game(s: &TestServer, token: &str) -> String {
    let response = s
        .post("/api/v1/scenarios/fixture/games")
        .bearer_auth(token)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 201);
    let body: Value = response.json().await.unwrap();
    body["game_id"].as_str().unwrap().to_owned()
}

fn count(s: &TestServer, table: &str) -> i64 {
    s.db()
        .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}

async fn error_code(response: Response) -> (u16, Value) {
    let status = response.status().as_u16();
    let body: Value = response.json().await.unwrap();
    (status, body["code"].clone())
}

#[tokio::test]
async fn a_first_sign_in_makes_an_account_of_the_guest() {
    let (s, google) = server().await;
    google.account("code-1", ADA, "ada@example.com");
    let guest = s.new_guest().await; // UUID 1
    let game = start_game(&s, &guest).await;

    let token = sign_in(&s, Some(&guest), "code-1").await;

    assert_ne!(token, guest);
    assert_eq!(game_of(&s, &token).await, Some(game));
    let account: (String, String, Option<String>, i64) = s
        .db()
        .query_row(
            "SELECT player_id, google_sub, email, created_at FROM accounts",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap();
    assert_eq!(
        account,
        (
            seq_uuid(1),
            ADA.into(),
            Some("ada@example.com".into()),
            START_MS
        )
    );
    assert_eq!(count(&s, "players"), 1);
}

#[tokio::test]
async fn signing_in_ends_the_guest_session() {
    let (s, google) = server().await;
    google.account("code-1", ADA, "ada@example.com");
    let guest = s.new_guest().await;
    let token = sign_in(&s, Some(&guest), "code-1").await;
    assert_eq!(status_of(&s, &guest).await, 401);
    assert_eq!(status_of(&s, &token).await, 200);
}

#[tokio::test]
async fn the_code_goes_to_google_with_our_credentials_and_the_one_time_secret() {
    let (s, google) = server().await;
    google.account("code-1", ADA, "ada@example.com");
    sign_in(&s, None, "code-1").await;
    let requests = google.requests();
    assert_eq!(requests.len(), 1);
    let field = |name: &str| requests[0].get(name).map(String::as_str);
    assert_eq!(field("grant_type"), Some("authorization_code"));
    assert_eq!(field("code"), Some("code-1"));
    assert_eq!(field("code_verifier"), Some(VERIFIER));
    assert_eq!(field("redirect_uri"), Some(REDIRECT));
    assert_eq!(field("client_id"), Some(CLIENT_ID));
    assert_eq!(field("client_secret"), Some(CLIENT_SECRET));
}

#[tokio::test]
async fn signing_in_needs_no_guest_session() {
    let (s, google) = server().await;
    google.account("code-1", ADA, "ada@example.com");
    let token = sign_in(&s, None, "code-1").await;
    assert_eq!(status_of(&s, &token).await, 200);
    assert_eq!((count(&s, "players"), count(&s, "accounts")), (1, 1));
}

#[tokio::test]
async fn an_expired_guest_session_carries_nothing_over() {
    let (s, google) = server().await;
    google.account("code-1", ADA, "ada@example.com");
    let guest = s.new_guest().await;
    start_game(&s, &guest).await;
    s.clock().advance(90 * 24 * 60 * 60 * 1000);
    let now = common::START_MS / 1000 + 90 * 24 * 60 * 60;
    let mut fresh = claims(ADA, "ada@example.com");
    fresh["iat"] = json!(now);
    fresh["exp"] = json!(now + 3600);
    google.on("code-1", Answer::Claims(fresh));
    let token = sign_in(&s, Some(&guest), "code-1").await;
    assert_eq!(game_of(&s, &token).await, None);
}

#[tokio::test]
async fn a_returning_player_gets_their_games_on_another_device() {
    let (s, google) = server().await;
    google.account("phone", ADA, "ada@example.com");
    google.account("laptop", ADA, "ada@example.com");
    let guest = s.new_guest().await;
    let game = start_game(&s, &guest).await;
    let phone = sign_in(&s, Some(&guest), "phone").await;

    let other_guest = s.new_guest().await;
    let laptop = sign_in(&s, Some(&other_guest), "laptop").await;

    assert_eq!(game_of(&s, &laptop).await, Some(game));
    // The phone stays signed in.
    assert_eq!(status_of(&s, &phone).await, 200);
    // The laptop's guest is gone, not left behind.
    assert_eq!((count(&s, "players"), count(&s, "sessions")), (1, 2));
}

#[tokio::test]
async fn a_guests_game_joins_an_account_that_has_none_on_the_case() {
    let (s, google) = server().await;
    google.account("first", ADA, "ada@example.com");
    google.account("second", ADA, "ada@example.com");
    sign_in(&s, None, "first").await;
    let guest = s.new_guest().await;
    let game = start_game(&s, &guest).await;

    let token = sign_in(&s, Some(&guest), "second").await;

    assert_eq!(game_of(&s, &token).await, Some(game.clone()));
    let read = s.get_as(&format!("/api/v1/games/{game}"), &token).send();
    assert_eq!(read.await.unwrap().status(), 200);
    assert_eq!(count(&s, "players"), 1);
}

#[tokio::test]
async fn signing_in_never_replaces_the_accounts_game() {
    let (s, google) = server().await;
    google.account("first", ADA, "ada@example.com");
    google.account("second", ADA, "ada@example.com");
    let account = sign_in(&s, None, "first").await;
    let kept = start_game(&s, &account).await;
    let guest = s.new_guest().await;
    start_game(&s, &guest).await;

    let token = sign_in(&s, Some(&guest), "second").await;

    assert_eq!(game_of(&s, &token).await, Some(kept));
    // The guest's own game went with the guest.
    assert_eq!((count(&s, "players"), count(&s, "games")), (1, 1));
}

#[tokio::test]
async fn each_case_is_decided_on_its_own() {
    let google = GoogleStub::start().await;
    let other = fixture_with(|f| f["id"] = json!("other"));
    let mut options = Options::with_google(google.url());
    options.scenarios.push(("other/v1.json".into(), other));
    let s = TestServer::start_with(options).await;
    google.account("first", ADA, "ada@example.com");
    google.account("second", ADA, "ada@example.com");
    let account = sign_in(&s, None, "first").await; // UUID 1
    let guest = s.new_guest().await; // the next player
    let player_of = |sql: &str| -> String { s.db().query_row(sql, [], |r| r.get(0)).unwrap() };
    let guest_id =
        player_of("SELECT id FROM players WHERE id NOT IN (SELECT player_id FROM accounts)");
    let account_id = player_of("SELECT player_id FROM accounts");
    s.seed_game(&SeedGame::on_fixture("kept", &account_id, &[]));
    s.seed_game(&SeedGame::on_fixture("dropped", &guest_id, &[]));
    s.seed_game(&SeedGame {
        scenario_id: "other",
        ..SeedGame::on_fixture("joins", &guest_id, &[])
    });

    sign_in(&s, Some(&guest), "second").await;

    let games: Vec<(String, String)> = s
        .db()
        .prepare("SELECT id, player_id FROM games ORDER BY id")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        games,
        [
            ("joins".into(), account_id.clone()),
            ("kept".into(), account_id)
        ]
    );
    assert_eq!(status_of(&s, &account).await, 200);
}

#[tokio::test]
async fn another_guests_game_stays_put() {
    let (s, google) = server().await;
    google.account("code-1", ADA, "ada@example.com");
    let guest = s.new_guest().await;
    let bystander = s.new_guest().await;
    let theirs = start_game(&s, &bystander).await;
    let token = sign_in(&s, Some(&guest), "code-1").await;
    assert_eq!(game_of(&s, &token).await, None);
    assert_eq!(game_of(&s, &bystander).await, Some(theirs));
}

#[tokio::test]
async fn signing_in_from_a_signed_in_session_moves_nothing_between_accounts() {
    let (s, google) = server().await;
    google.account("ada", ADA, "ada@example.com");
    google.account("grace", GRACE, "grace@example.com");
    google.account("ada-again", ADA, "ada@example.com");
    let ada = sign_in(&s, None, "ada").await;
    let game = start_game(&s, &ada).await;

    let grace = sign_in(&s, Some(&ada), "grace").await;

    assert_eq!(game_of(&s, &grace).await, None);
    // Ada's session on this device ended; her account and game didn't.
    assert_eq!(status_of(&s, &ada).await, 401);
    let ada = sign_in(&s, None, "ada-again").await;
    assert_eq!(game_of(&s, &ada).await, Some(game));
}

#[tokio::test]
async fn signing_in_again_changes_nothing_on_the_account() {
    let (s, google) = server().await;
    google.account("first", ADA, "ada@example.com");
    google.account("second", ADA, "ada@new.example");
    sign_in(&s, None, "first").await;
    sign_in(&s, None, "second").await;
    let email: String = s
        .db()
        .query_row("SELECT email FROM accounts", [], |r| r.get(0))
        .unwrap();
    assert_eq!(email, "ada@example.com");
}

#[tokio::test]
async fn an_unverified_email_isnt_stored() {
    let (s, google) = server().await;
    let mut unverified = claims(ADA, "someone@else.example");
    unverified["email_verified"] = json!(false);
    google.on("code-1", Answer::Claims(unverified));
    sign_in(&s, None, "code-1").await;
    let email: Option<String> = s
        .db()
        .query_row("SELECT email FROM accounts", [], |r| r.get(0))
        .unwrap();
    assert_eq!(email, None);
}

#[tokio::test]
async fn a_code_google_refuses_changes_nothing() {
    let (s, google) = server().await;
    google.account("code-1", ADA, "ada@example.com");
    let guest = s.new_guest().await;
    let game = start_game(&s, &guest).await;
    let response = send_code(&s, Some(&guest), "made-up").await;
    assert_eq!(error_code(response).await, (400, json!("sign_in_refused")));
    assert_eq!(game_of(&s, &guest).await, Some(game));
    assert_eq!(count(&s, "accounts"), 0);
}

#[tokio::test]
async fn a_code_works_once() {
    let (s, google) = server().await;
    google.account("code-1", ADA, "ada@example.com");
    sign_in(&s, None, "code-1").await;
    let response = send_code(&s, None, "code-1").await;
    assert_eq!(error_code(response).await, (400, json!("sign_in_refused")));
}

#[tokio::test]
async fn sign_in_is_unavailable_when_google_fails() {
    let (s, google) = server().await;
    let garbage = json!({ "access_token": "a", "token_type": "Bearer" }).to_string();
    let our_fault = json!({ "error": "invalid_client" }).to_string();
    google.on("down", Answer::Raw(503, "overloaded".into()));
    google.on("garbage", Answer::Raw(200, "<html>".into()));
    google.on("no-id-token", Answer::Raw(200, garbage));
    google.on("bad-secret", Answer::Raw(401, our_fault));
    google.on("hangs", Answer::Hang);
    let guest = s.new_guest().await;
    for code in ["down", "garbage", "no-id-token", "bad-secret", "hangs"] {
        let response = send_code(&s, Some(&guest), code).await;
        assert_eq!(
            error_code(response).await,
            (503, json!("sign_in_unavailable")),
            "{code}"
        );
    }
    assert_eq!(status_of(&s, &guest).await, 200);
    assert_eq!(count(&s, "accounts"), 0);
}

#[tokio::test]
async fn an_id_token_that_isnt_for_us_is_refused() {
    let (s, google) = server().await;
    let wrong = |field: &str, value: Value| {
        let mut claims = claims(ADA, "ada@example.com");
        claims[field] = value;
        Answer::Claims(claims)
    };
    google.on("other-app", wrong("aud", json!("another-app")));
    google.on("not-google", wrong("iss", json!("https://evil.example")));
    google.on("expired", wrong("exp", json!(START_MS / 1000 - 1)));
    for code in ["other-app", "not-google", "expired"] {
        let response = send_code(&s, None, code).await;
        assert_eq!(
            error_code(response).await,
            (503, json!("sign_in_unavailable")),
            "{code}"
        );
    }
    assert_eq!(count(&s, "accounts"), 0);
}

#[tokio::test]
async fn sign_in_is_unavailable_when_it_isnt_configured() {
    let s = TestServer::start().await;
    let response = send_code(&s, None, "code-1").await;
    assert_eq!(
        error_code(response).await,
        (503, json!("sign_in_unavailable"))
    );
}

#[tokio::test]
async fn a_malformed_sign_in_is_a_bad_request() {
    let (s, _google) = server().await;
    for body in [
        json!({}),
        json!({ "code": "code-1" }),
        json!({ "code": "code-1", "code_verifier": VERIFIER, "redirect_uri": "not a url" }),
    ] {
        let response = s.post("/api/v1/sessions").json(&body).send();
        assert_eq!(
            error_code(response.await.unwrap()).await,
            (400, json!("bad_request")),
            "{body}"
        );
    }
    assert_eq!(count(&s, "players"), 0);
}

#[tokio::test]
async fn signing_out_ends_only_this_session() {
    let (s, google) = server().await;
    google.account("phone", ADA, "ada@example.com");
    google.account("laptop", ADA, "ada@example.com");
    let phone = sign_in(&s, None, "phone").await;
    let laptop = sign_in(&s, None, "laptop").await;
    let game = start_game(&s, &phone).await;

    let response = s
        .delete("/api/v1/sessions/current")
        .bearer_auth(&phone)
        .send()
        .await
        .unwrap();

    assert_eq!(response.status(), 204);
    assert_eq!(status_of(&s, &phone).await, 401);
    assert_eq!(game_of(&s, &laptop).await, Some(game));
}

#[tokio::test]
async fn signing_out_needs_a_session() {
    let s = TestServer::start().await;
    let response = s.delete("/api/v1/sessions/current").send().await.unwrap();
    assert_eq!(response.status(), 401);
}

#[tokio::test]
async fn a_storage_failure_reading_the_session_stops_the_sign_in() {
    // Going on as if there were no session would leave the guest's games behind.
    let (s, google) = server().await;
    google.account("code", ADA, "ada@example.com");
    let guest = s.new_guest().await;
    s.db()
        .execute_batch(
            "CREATE TRIGGER broken BEFORE UPDATE ON sessions
             BEGIN SELECT RAISE(ABORT, 'broken'); END;",
        )
        .unwrap();

    let response = send_code(&s, Some(&guest), "code").await;

    assert_eq!(response.status(), 500);
    assert_eq!(count(&s, "accounts"), 0);
}

/// `RAISE(IGNORE)` skips the insert, as a taken alias does.
#[tokio::test]
async fn a_sign_in_that_finds_no_free_alias_stores_nothing() {
    let (s, google) = server().await;
    google.on("ada", Answer::Claims(claims(ADA, "ada@example.com")));
    s.db()
        .execute_batch(
            "CREATE TRIGGER all_taken BEFORE INSERT ON accounts
             BEGIN SELECT RAISE(IGNORE); END;",
        )
        .unwrap();
    let response = send_code(&s, None, "ada").await;
    assert_eq!(response.status(), 500);
    for table in ["players", "accounts", "sessions"] {
        assert_eq!(count(&s, table), 0, "{table}");
    }
}
