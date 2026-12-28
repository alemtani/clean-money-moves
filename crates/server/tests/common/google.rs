//! A stub of Google's token endpoint for the sign-in tests. Each code is good for one ID token,
//! made of the claims the test gave it.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Form, Json};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::{Value, json};
use tokio::net::TcpListener;

use super::START_MS;

pub const CLIENT_ID: &str = "our-app.apps.googleusercontent.com";
pub const CLIENT_SECRET: &str = "shh";
/// What the app sends with every code in these tests.
pub const VERIFIER: &str = "the-one-time-secret-this-browser-kept-0123456789";
pub const REDIRECT: &str = "https://app.example/";

/// How the stub answers.
#[derive(Clone)]
pub enum Answer {
    /// An ID token with these claims, once. A second use of the code is refused.
    Claims(Value),
    /// This status and body, every time.
    Raw(u16, String),
    /// Nothing: the request hangs.
    Hang,
}

#[derive(Default)]
struct Stub {
    answers: Mutex<HashMap<String, Answer>>,
    requests: Mutex<Vec<HashMap<String, String>>>,
}

#[derive(Clone)]
pub struct GoogleStub {
    stub: Arc<Stub>,
    url: String,
}

/// The claims of a good ID token for the Google account `sub`: issued to our app, by Google,
/// good for an hour.
pub fn claims(sub: &str, email: &str) -> Value {
    json!({
        "iss": "https://accounts.google.com",
        "aud": CLIENT_ID,
        "sub": sub,
        "email": email,
        "email_verified": true,
        "iat": START_MS / 1000,
        "exp": START_MS / 1000 + 3600
    })
}

/// A JSON web token of these claims. Its signature is junk: the server gets the token straight
/// from Google over HTTPS and doesn't check it.
fn id_token(claims: &Value) -> String {
    let part = |json: &Value| URL_SAFE_NO_PAD.encode(json.to_string());
    let header = part(&json!({ "alg": "RS256", "kid": "1", "typ": "JWT" }));
    format!("{header}.{}.c2lnbmF0dXJl", part(claims))
}

impl GoogleStub {
    pub async fn start() -> GoogleStub {
        let stub = Arc::new(Stub::default());
        let app = axum::Router::new()
            .route("/token", post(token))
            .with_state(Arc::clone(&stub));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/token", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        GoogleStub { stub, url }
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    /// Answer `code` with `answer`.
    pub fn on(&self, code: &str, answer: Answer) {
        self.stub
            .answers
            .lock()
            .unwrap()
            .insert(code.to_owned(), answer);
    }

    /// `code` signs in the Google account `sub`.
    pub fn account(&self, code: &str, sub: &str, email: &str) {
        self.on(code, Answer::Claims(claims(sub, email)));
    }

    /// Every request's form fields so far.
    pub fn requests(&self) -> Vec<HashMap<String, String>> {
        self.stub.requests.lock().unwrap().clone()
    }
}

async fn token(
    State(stub): State<Arc<Stub>>,
    Form(form): Form<HashMap<String, String>>,
) -> Response {
    stub.requests.lock().unwrap().push(form.clone());
    let code = form.get("code").cloned().unwrap_or_default();
    let answer = {
        let mut answers = stub.answers.lock().unwrap();
        match answers.get(&code).cloned() {
            Some(Answer::Claims(claims)) => {
                answers.remove(&code);
                Some(Answer::Claims(claims))
            }
            other => other,
        }
    };
    match answer {
        Some(Answer::Claims(claims)) => Json(json!({
            "access_token": "unused",
            "token_type": "Bearer",
            "expires_in": 3599,
            "scope": "openid email",
            "id_token": id_token(&claims)
        }))
        .into_response(),
        Some(Answer::Raw(status, body)) => {
            (StatusCode::from_u16(status).unwrap(), body).into_response()
        }
        Some(Answer::Hang) => std::future::pending().await,
        None => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "invalid_grant", "error_description": "Bad Request" })),
        )
            .into_response(),
    }
}
