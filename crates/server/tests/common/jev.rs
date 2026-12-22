//! A stub of OpenRouter's Decisions API for the grading tests: it records every request and
//! answers each with the credit set for its reason, or fails, and can hold its answers back.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::sync::watch;

/// The dated snapshot the stub says answered: the pinned one, as OpenRouter names it.
pub const ANSWERED_BY: &str = "typesafe/jev-1.14-20261014";

#[derive(Default)]
struct Stub {
    requests: Mutex<Vec<Value>>,
    /// Each reason's credit; a reason not listed gets 1.
    credits: Mutex<HashMap<String, f64>>,
    failing: Mutex<bool>,
}

/// The running stub. Dropping it doesn't stop it: it lives as long as the test's runtime.
#[derive(Clone)]
pub struct JevStub {
    stub: Arc<Stub>,
    open: Arc<watch::Sender<bool>>,
    url: String,
}

impl JevStub {
    pub async fn start() -> JevStub {
        let stub = Arc::new(Stub::default());
        let (open, _) = watch::channel(true);
        let open = Arc::new(open);
        let app = axum::Router::new()
            .route("/decisions", post(decide))
            .with_state((Arc::clone(&stub), Arc::clone(&open)));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/decisions", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        JevStub { stub, open, url }
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    /// Every request so far, in the order they arrived.
    pub fn requests(&self) -> Vec<Value> {
        self.stub.requests.lock().unwrap().clone()
    }

    /// Wait until `n` requests have arrived, and no more come in the next few sweeps.
    pub async fn wait_for(&self, n: usize) {
        for _ in 0..200 {
            if self.requests().len() >= n {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        assert_eq!(self.requests().len(), n, "requests to the stub Jev");
    }

    /// The reason each request graded, sorted.
    pub fn reasons(&self) -> Vec<String> {
        let mut reasons: Vec<String> = self
            .requests()
            .iter()
            .map(|r| r["state"]["player_reason"].as_str().unwrap().to_owned())
            .collect();
        reasons.sort();
        reasons
    }

    pub fn credit(&self, reason: &str, credit: f64) {
        self.stub
            .credits
            .lock()
            .unwrap()
            .insert(reason.to_owned(), credit);
    }

    /// From now on, answer `503`, or answer again.
    pub fn fail(&self, failing: bool) {
        *self.stub.failing.lock().unwrap() = failing;
    }

    /// Hold every answer back until [`JevStub::release`]. Requests are still recorded as they
    /// arrive.
    pub fn hold(&self) {
        self.open.send_replace(false);
    }

    pub fn release(&self) {
        self.open.send_replace(true);
    }
}

type StubState = (Arc<Stub>, Arc<watch::Sender<bool>>);

async fn decide(State((stub, open)): State<StubState>, Json(request): Json<Value>) -> Response {
    stub.requests.lock().unwrap().push(request.clone());
    let mut gate = open.subscribe();
    gate.wait_for(|open| *open).await.unwrap();
    if *stub.failing.lock().unwrap() {
        return (StatusCode::SERVICE_UNAVAILABLE, "overloaded").into_response();
    }
    let reason = request["state"]["player_reason"]
        .as_str()
        .unwrap_or_default();
    let credit = stub
        .credits
        .lock()
        .unwrap()
        .get(reason)
        .copied()
        .unwrap_or(1.0);
    Json(json!({
        "model": ANSWERED_BY,
        "answers": { "meets_criteria": { "type": "noul", "noul": credit } }
    }))
    .into_response()
}
