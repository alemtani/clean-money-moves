//! A stub Decisions API on a local port: it answers every request with one canned reply and
//! keeps what it was sent.
#![allow(dead_code)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use tokio::net::TcpListener;

pub const FIXTURE: &str = include_str!("../../../../fixtures/scenarios/fixture/v1.json");

/// What the stub was sent: the `Authorization` header and the body.
#[derive(Debug, Clone, Default)]
pub struct Sent {
    pub authorization: Option<String>,
    pub body: Option<serde_json::Value>,
}

pub struct Stub {
    pub url: String,
    /// The last request.
    pub sent: Arc<Mutex<Sent>>,
    /// Every request's body, in the order they arrived.
    pub bodies: Arc<Mutex<Vec<serde_json::Value>>>,
}

/// Start a stub that answers `status` with `body`, after `delay`.
pub async fn stub(status: u16, body: serde_json::Value, delay: Duration) -> Stub {
    stub_with(move |_| (status, body.clone()), delay).await
}

type Answer = dyn Fn(&serde_json::Value) -> (u16, serde_json::Value) + Send + Sync;

/// Start a stub that answers each request with `answer(request body)`, after `delay`.
pub async fn stub_with(
    answer: impl Fn(&serde_json::Value) -> (u16, serde_json::Value) + Send + Sync + 'static,
    delay: Duration,
) -> Stub {
    let answer: Arc<Answer> = Arc::new(answer);
    let sent = Arc::new(Mutex::new(Sent::default()));
    let bodies = Arc::new(Mutex::new(Vec::new()));
    let (keep, keep_all) = (sent.clone(), bodies.clone());
    let handler = move |headers: HeaderMap, request: String| {
        let (keep, keep_all, answer) = (keep.clone(), keep_all.clone(), answer.clone());
        async move {
            let body: serde_json::Value =
                serde_json::from_str(&request).unwrap_or(serde_json::Value::Null);
            *keep.lock().unwrap() = Sent {
                authorization: headers
                    .get("authorization")
                    .map(|v| v.to_str().unwrap().to_owned()),
                body: Some(body.clone()).filter(|b| !b.is_null()),
            };
            keep_all.lock().unwrap().push(body.clone());
            let (status, reply) = answer(&body);
            tokio::time::sleep(delay).await;
            (StatusCode::from_u16(status).unwrap(), reply.to_string())
        }
    };
    let app = Router::new().route("/api/alpha/decisions", post(handler));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!(
        "http://{}/api/alpha/decisions",
        listener.local_addr().unwrap()
    );
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    Stub { url, sent, bodies }
}

/// A Decisions API reply choosing among the fixture's clients with these probabilities.
pub fn choice_reply(model: &str, probabilities: [f64; 5]) -> serde_json::Value {
    let [a, b, c, d, e] = probabilities;
    serde_json::json!({
        "id": "gen-1",
        "model": model,
        "provider": "TypeSafe",
        "answers": {
            "launderer": {
                "type": "choice",
                "choice": "E",
                "confidence": 0.0,
                "probabilities": { "A": a, "B": b, "C": c, "D": d, "E": e },
                "evidence": []
            }
        },
        "usage": { "input_tokens": 900, "output_tokens": 1, "cost": 0.001 }
    })
}

/// A Decisions API reply grading a reason with this probability of yes.
pub fn noul_reply(model: &str, probability: f64) -> serde_json::Value {
    serde_json::json!({
        "id": "gen-2",
        "model": model,
        "provider": "TypeSafe",
        "answers": { "meets_criteria": { "type": "noul", "noul": probability } },
        "usage": { "input_tokens": 300, "output_tokens": 1, "cost": 0.0003 }
    })
}

/// The kind of fixture sample a grading request carries, read off its reason, which the fixture
/// writes so that it says: the right ones are the long ones, the short right ones are the ones
/// listed here, and the rest are graded as not right.
pub fn is_right_sample(body: &serde_json::Value) -> bool {
    const SHORT_RIGHT: [&str; 5] = [
        "same flour mill, same cash amount daily, matches its card",
        "salary in, rent and shopping out, as its card says",
        "sponsors and box renewals, money stayed in the club",
        "AUD to its usual tour operator, and the school trip money went on to it",
        "one-off senders, then the money sent abroad",
    ];
    let reason = body["state"]["player_reason"].as_str().unwrap_or_default();
    reason.contains("[leak:samples-") || SHORT_RIGHT.contains(&reason)
}
