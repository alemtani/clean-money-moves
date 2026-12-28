//! Responses are compressed when the client asks (DECISIONS.md: every response carries the
//! whole view, compressed): the case list and a game view.

mod common;

use std::io::Read;

use common::{TestServer, seq_uuid};
use serde_json::{Value, json};

const CASES: &str = "/api/v1/scenarios";

fn expected_cases() -> Value {
    json!({ "cases": [{
        "scenario_id": "fixture", "title": "Five on Fixture Street",
        "bank_name": "Fixture Bank", "country": "United Kingdom",
        "status": "not_started", "game_id": null, "can_start_over": false
    }]})
}

async fn fetch(
    s: &TestServer,
    path: &str,
    token: &str,
    accept: Option<&str>,
) -> (Option<String>, Vec<u8>) {
    let mut request = s.get_as(path, token);
    if let Some(accept) = accept {
        request = request.header("accept-encoding", accept);
    }
    let response = request.send().await.unwrap();
    assert_eq!(response.status(), 200);
    let encoding = response
        .headers()
        .get("content-encoding")
        .map(|v| v.to_str().unwrap().to_owned());
    (encoding, response.bytes().await.unwrap().to_vec())
}

fn brotli(body: &[u8]) -> Value {
    let mut plain = Vec::new();
    brotli::Decompressor::new(body, 4096)
        .read_to_end(&mut plain)
        .unwrap();
    serde_json::from_slice(&plain).unwrap()
}

fn gzip(body: &[u8]) -> Value {
    let mut plain = Vec::new();
    flate2::read::GzDecoder::new(body)
        .read_to_end(&mut plain)
        .unwrap();
    serde_json::from_slice(&plain).unwrap()
}

#[tokio::test]
async fn brotli_when_asked() {
    let s = TestServer::start().await;
    let token = s.new_player().await;
    let (encoding, body) = fetch(&s, CASES, &token, Some("br")).await;
    assert_eq!(encoding.as_deref(), Some("br"));
    assert_eq!(brotli(&body), expected_cases());
}

#[tokio::test]
async fn gzip_when_asked() {
    let s = TestServer::start().await;
    let token = s.new_player().await;
    let (encoding, body) = fetch(&s, CASES, &token, Some("gzip")).await;
    assert_eq!(encoding.as_deref(), Some("gzip"));
    assert_eq!(gzip(&body), expected_cases());
}

#[tokio::test]
async fn plain_when_not_asked() {
    let s = TestServer::start().await;
    let token = s.new_player().await;
    let (encoding, body) = fetch(&s, CASES, &token, None).await;
    assert_eq!(encoding, None);
    assert_eq!(
        serde_json::from_slice::<Value>(&body).unwrap(),
        expected_cases()
    );
}

/// A game view comes back compressed when asked, and decompresses to the view that started it.
#[tokio::test]
async fn a_game_view_is_compressed_when_asked() {
    let s = TestServer::start().await;
    let token = s.new_player().await;
    let started = s
        .post("/api/v1/scenarios/fixture/games")
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert_eq!(started.status(), 201);
    let view = started.json::<Value>().await.unwrap()["view"].clone();
    let path = format!("/api/v1/games/{}", seq_uuid(2));
    let (encoding, body) = fetch(&s, &path, &token, Some("br")).await;
    assert_eq!(encoding.as_deref(), Some("br"));
    assert_eq!(brotli(&body), view);
    let (encoding, body) = fetch(&s, &path, &token, Some("gzip")).await;
    assert_eq!(encoding.as_deref(), Some("gzip"));
    assert_eq!(gzip(&body), view);
    let (encoding, body) = fetch(&s, &path, &token, None).await;
    assert_eq!(encoding, None);
    assert_eq!(serde_json::from_slice::<Value>(&body).unwrap(), view);
}
