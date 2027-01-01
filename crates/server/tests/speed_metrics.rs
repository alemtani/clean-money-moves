//! `GET /metrics`: how many requests each endpoint gets, how they end and how long they take.

mod common;

use common::google::{Answer, GoogleStub, REDIRECT, VERIFIER};
use common::{Options, TestServer};
use serde_json::json;

/// The value of the metric line that starts with `series`, if there is one.
async fn value(s: &TestServer, series: &str) -> Option<f64> {
    let text = s.metrics().await.text().await.unwrap();
    text.lines()
        .find_map(|l| l.strip_prefix(series)?.strip_prefix(' '))
        .map(|v| v.parse().unwrap())
}

/// How many requests an endpoint answered with `status`.
async fn requests(s: &TestServer, method: &str, route: &str, status: u16) -> Option<f64> {
    let labels = format!("{{method=\"{method}\",route=\"{route}\",status=\"{status}\"}}");
    value(s, &format!("api_request_seconds_count{labels}")).await
}

#[tokio::test]
async fn each_endpoint_counts_its_requests_by_how_they_ended() {
    let s = TestServer::start().await;
    let token = s.new_guest().await;
    for _ in 0..2 {
        s.get("/api/v1/scenarios").send().await.unwrap();
    }
    s.get_as("/api/v1/scenarios", &token).send().await.unwrap();
    assert_eq!(
        requests(&s, "POST", "/api/v1/sessions", 201).await,
        Some(1.0)
    );
    assert_eq!(
        requests(&s, "GET", "/api/v1/scenarios", 401).await,
        Some(2.0)
    );
    assert_eq!(
        requests(&s, "GET", "/api/v1/scenarios", 200).await,
        Some(1.0)
    );
    assert_eq!(requests(&s, "GET", "/api/v1/account", 200).await, None);
}

#[tokio::test]
async fn a_game_counts_under_its_endpoint_never_its_id() {
    let s = TestServer::start().await;
    let token = s.new_guest().await;
    for id in ["g-1", "g-2"] {
        let path = format!("/api/v1/games/{id}");
        s.get_as(&path, &token).send().await.unwrap();
    }
    let route = "/api/v1/games/{game_id}";
    assert_eq!(requests(&s, "GET", route, 404).await, Some(2.0));
    let text = s.metrics().await.text().await.unwrap();
    assert!(!text.contains("g-1"), "{text}");
}

#[tokio::test]
async fn files_and_unknown_paths_are_not_api_requests() {
    let s = TestServer::start_with(Options::with_web(&[("index.html", "app")])).await;
    for path in ["/", "/nope", "/api/v1/nope"] {
        s.get(path).send().await.unwrap();
    }
    let text = s.metrics().await.text().await.unwrap();
    assert!(!text.contains("api_request_seconds"), "{text}");
}

/// Google doesn't answer, and the server gives up on it after 0.5 s.
#[tokio::test]
async fn a_slow_request_is_measured_in_seconds() {
    let google = GoogleStub::start().await;
    google.on("code-1", Answer::Hang);
    let s = TestServer::start_with(Options::with_google(google.url())).await;
    let body = json!({ "code": "code-1", "code_verifier": VERIFIER, "redirect_uri": REDIRECT });
    let request = s.post("/api/v1/sessions").json(&body);
    assert_eq!(request.send().await.unwrap().status(), 503);
    let labels = r#"{method="POST",route="/api/v1/sessions",status="503"}"#;
    let seconds = value(&s, &format!("api_request_seconds_sum{labels}")).await;
    assert!((0.5..5.0).contains(&seconds.unwrap()), "{seconds:?}");
}
