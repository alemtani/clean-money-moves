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
    pub sent: Arc<Mutex<Sent>>,
}

/// Start a stub that answers `status` with `body`, after `delay`.
pub async fn stub(status: u16, body: serde_json::Value, delay: Duration) -> Stub {
    let sent = Arc::new(Mutex::new(Sent::default()));
    let keep = sent.clone();
    let handler = move |headers: HeaderMap, request: String| {
        let keep = keep.clone();
        let body = body.clone();
        async move {
            *keep.lock().unwrap() = Sent {
                authorization: headers
                    .get("authorization")
                    .map(|v| v.to_str().unwrap().to_owned()),
                body: serde_json::from_str(&request).ok(),
            };
            tokio::time::sleep(delay).await;
            (StatusCode::from_u16(status).unwrap(), body.to_string())
        }
    };
    let app = Router::new().route("/api/alpha/decisions", post(handler));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!(
        "http://{}/api/alpha/decisions",
        listener.local_addr().unwrap()
    );
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    Stub { url, sent }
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
