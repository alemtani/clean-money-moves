//! Acting on a game over the API: the action bodies, idempotency keys and a request with both
//! preconditions, shared by the tests that play games.

use reqwest::Response;
use serde_json::{Value, json};

use super::TestServer;

pub fn actions_path(id: &str) -> String {
    format!("/api/v1/games/{id}/actions")
}

/// A day over, with these decisions; anyone left out counts as kept.
pub fn end_day(decisions: &[Value]) -> Value {
    json!({ "type": "end_day", "started_at": 1_000, "decisions": decisions, "ended_at": 3_000 })
}

/// A day over with everyone in the queue kept.
pub fn day_kept() -> Value {
    end_day(&[])
}

pub fn watch(client: &str) -> Value {
    decide(client, "watch")
}

pub fn close(client: &str) -> Value {
    decide(client, "close")
}

pub fn report(client: &str) -> Value {
    decide(client, "report")
}

fn decide(client: &str, decision: &str) -> Value {
    json!({ "client": client, "decision": decision, "at": 2_000 })
}

pub fn give_up() -> Value {
    json!({ "type": "give_up" })
}

/// The fixture's first `n` days with everyone kept.
pub fn days_kept(n: usize) -> Vec<Value> {
    vec![day_kept(); n]
}

/// `before`, then `after`.
pub fn then(mut before: Vec<Value>, after: impl IntoIterator<Item = Value>) -> Vec<Value> {
    before.extend(after);
    before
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

/// The `n`th key of a game played step by step: `0000000n-aaaa-4aaa-8aaa-aaaaaaaaaaaa`.
pub fn key(n: u32) -> String {
    format!("{n:08}-aaaa-4aaa-8aaa-aaaaaaaaaaaa")
}

/// Apply `steps` in order from version 0, step *n* with [`key`]`(n)` and `If-Match: "v<n-1>"`.
/// Every step but the last must be `200`; the last one's response is returned.
pub async fn play(s: &TestServer, token: &str, id: &str, steps: &[Value]) -> Response {
    let (last, before) = steps.split_last().unwrap();
    for (n, step) in (1..).zip(before) {
        let tag = format!("\"v{}\"", n - 1);
        let response = act(s, token, id, &tag, &key(n), step).await;
        assert_eq!(response.status(), 200, "step {n}: {step}");
    }
    let n = u32::try_from(steps.len()).unwrap();
    act(s, token, id, &format!("\"v{}\"", n - 1), &key(n), last).await
}
