//! Acting on a game over the API: the action bodies, idempotency keys and a request with both
//! preconditions, shared by the tests that play games.

use reqwest::Response;
use serde_json::{Value, json};

use super::TestServer;

pub fn actions_path(id: &str) -> String {
    format!("/api/v1/games/{id}/actions")
}

/// End the day with every client on EDD.
pub fn end_day() -> Value {
    decide(&[])
}

/// End the day with these decisions: (client, `"close"` or `"sar"`, reason).
pub fn decide(decisions: &[(&str, &str, &str)]) -> Value {
    let decisions: Vec<Value> = decisions
        .iter()
        .map(|(client, decision, reason)| {
            json!({ "client": client, "decision": decision, "reason": reason })
        })
        .collect();
    json!({ "type": "end_day", "decisions": decisions })
}

/// An action with both preconditions.
pub async fn act(
    s: &TestServer,
    token: &str,
    id: &str,
    tag: &str,
    key: &str,
    body: &Value,
) -> Response {
    s.post(&actions_path(id))
        .bearer_auth(token)
        .header("if-match", tag)
        .header("idempotency-key", key)
        .json(body)
        .send()
        .await
        .unwrap()
}

/// End the day with a SAR on `client` and everyone else on EDD.
pub fn file_sar(client: &str, reason: &str) -> Value {
    decide(&[(client, "sar", reason)])
}

/// End the day closing `client`, everyone else on EDD.
pub fn close(client: &str, reason: &str) -> Value {
    decide(&[(client, "close", reason)])
}

pub fn give_up() -> Value {
    json!({ "type": "give_up" })
}

/// The `n`th key of a game played step by step: `0000000n-aaaa-4aaa-8aaa-aaaaaaaaaaaa`.
pub fn key(n: u32) -> String {
    format!("{n:08}-aaaa-4aaa-8aaa-aaaaaaaaaaaa")
}
