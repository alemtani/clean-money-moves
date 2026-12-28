//! `GET` and `PATCH /api/v1/account`: a signed-in player's alias (DESIGN.md §6.3).

mod common;

use common::google::{GoogleStub, REDIRECT, VERIFIER};
use common::{Options, TestServer};
use reqwest::Response;
use serde_json::{Value, json};

/// A server with the Google accounts `people` signed in, and their tokens.
async fn signed_in(people: &[&str]) -> (TestServer, Vec<String>) {
    let google = GoogleStub::start().await;
    let s = TestServer::start_with(Options::with_google(google.url())).await;
    let mut tokens = Vec::new();
    for sub in people {
        google.account(sub, sub, "someone@example.com");
        let body = json!({ "code": sub, "code_verifier": VERIFIER, "redirect_uri": REDIRECT });
        let response = s.post("/api/v1/sessions").json(&body).send().await.unwrap();
        assert_eq!(response.status(), 201);
        let body: Value = response.json().await.unwrap();
        tokens.push(body["token"].as_str().unwrap().to_owned());
    }
    (s, tokens)
}

async fn alias(s: &TestServer, token: &str) -> String {
    let response = s.get_as("/api/v1/account", token).send().await.unwrap();
    assert_eq!(response.status(), 200);
    let body: Value = response.json().await.unwrap();
    assert_eq!(body, json!({ "alias": body["alias"] }));
    body["alias"].as_str().unwrap().to_owned()
}

async fn rename(s: &TestServer, token: &str, alias: &str) -> Response {
    s.patch("/api/v1/account")
        .bearer_auth(token)
        .json(&json!({ "alias": alias }))
        .send()
        .await
        .unwrap()
}

#[tokio::test]
async fn a_new_account_has_a_made_up_alias() {
    // The first account's player is UUID 1 and its alias comes from UUID 2, which as a
    // number is 0x4000_8000_0000_0000_0002. Its last four decimal digits are 2354.
    let (s, tokens) = signed_in(&["ada"]).await;
    assert_eq!(alias(&s, &tokens[0]).await, "analyst-2354");
}

#[tokio::test]
async fn new_accounts_get_different_aliases() {
    let (s, tokens) = signed_in(&["ada", "grace", "alan"]).await;
    let mut aliases = Vec::new();
    for token in &tokens {
        aliases.push(alias(&s, token).await);
    }
    aliases.sort();
    aliases.dedup();
    assert_eq!(aliases.len(), 3);
}

#[tokio::test]
async fn a_player_can_change_their_alias() {
    let (s, tokens) = signed_in(&["ada"]).await;
    let response = rename(&s, &tokens[0], "Ada_L-1815").await;
    assert_eq!(response.status(), 200);
    assert_eq!(
        response.json::<Value>().await.unwrap(),
        json!({ "alias": "Ada_L-1815" })
    );
    assert_eq!(alias(&s, &tokens[0]).await, "Ada_L-1815");
}

#[tokio::test]
async fn a_taken_alias_is_refused_whatever_its_capitals() {
    let (s, tokens) = signed_in(&["ada", "grace"]).await;
    rename(&s, &tokens[0], "Moneypenny").await;
    let before = alias(&s, &tokens[1]).await;
    for taken in ["Moneypenny", "moneypenny", "MONEYPENNY"] {
        let response = rename(&s, &tokens[1], taken).await;
        assert_eq!(response.status(), 409, "{taken}");
        let body: Value = response.json().await.unwrap();
        assert_eq!(body["code"], "alias_taken");
        assert_eq!(body["message"], "That alias is taken.");
    }
    assert_eq!(alias(&s, &tokens[1]).await, before);
}

#[tokio::test]
async fn a_player_can_change_the_capitals_of_their_own_alias() {
    let (s, tokens) = signed_in(&["ada"]).await;
    rename(&s, &tokens[0], "moneypenny").await;
    assert_eq!(rename(&s, &tokens[0], "MoneyPenny").await.status(), 200);
    assert_eq!(alias(&s, &tokens[0]).await, "MoneyPenny");
}

#[tokio::test]
async fn an_alias_is_3_to_20_letters_numbers_hyphens_or_underscores() {
    let (s, tokens) = signed_in(&["ada"]).await;
    for good in ["abc", "abcdefghijklmnopqrst", "A-1", "___"] {
        assert_eq!(rename(&s, &tokens[0], good).await.status(), 200, "{good}");
    }
    for bad in [
        "",
        "ab",
        "abcdefghijklmnopqrstu",
        "two words",
        "é-clair",
        "a.b",
        "ada\n",
    ] {
        let response = rename(&s, &tokens[0], bad).await;
        assert_eq!(response.status(), 400, "{bad:?}");
        let body: Value = response.json().await.unwrap();
        assert_eq!(body["code"], "bad_request");
        assert_eq!(
            body["message"],
            "An alias is 3 to 20 letters, numbers, hyphens or underscores."
        );
    }
}

#[tokio::test]
async fn a_malformed_change_is_a_bad_request() {
    let (s, tokens) = signed_in(&["ada"]).await;
    let request = s.patch("/api/v1/account").bearer_auth(&tokens[0]);
    let response = request.json(&json!({})).send().await.unwrap();
    assert_eq!(response.status(), 400);
}

#[tokio::test]
async fn a_guest_has_no_account() {
    let (s, _) = signed_in(&["ada"]).await;
    let guest = s.new_player().await;
    let read = s.get_as("/api/v1/account", &guest).send().await.unwrap();
    assert_eq!(read.status(), 404);
    assert_eq!(rename(&s, &guest, "Moneypenny").await.status(), 404);
}

#[tokio::test]
async fn the_account_needs_a_session() {
    let s = TestServer::start().await;
    let read = s.get("/api/v1/account").send().await.unwrap();
    assert_eq!(read.status(), 401);
}

#[tokio::test]
async fn a_storage_failure_is_an_error_not_a_taken_alias() {
    let (s, tokens) = signed_in(&["ada"]).await;
    s.db().execute_batch("DROP TABLE accounts").unwrap();
    assert_eq!(rename(&s, &tokens[0], "ada").await.status(), 500);
}
