//! The production container's routes: the health check, and the built web app served from
//! `WEB_DIR` on the API's origin.

mod common;

use common::{Options, TestServer, error_body, header, status_and_json};
use server::StartupError;

const INDEX: &str = "<!doctype html><title>Clean Money Moves</title>";
const SCRIPT: &str = "console.log('app');";

async fn with_app() -> TestServer {
    TestServer::start_with(Options::with_web(&[
        ("index.html", INDEX),
        ("assets/app-1a2b.js", SCRIPT),
    ]))
    .await
}

async fn not_found(s: &TestServer, request: reqwest::RequestBuilder, what: &str) {
    let (status, body) = status_and_json(request.send().await.unwrap()).await;
    assert_eq!(
        (status, body),
        (404, error_body("not_found", "not found")),
        "{what} on {}",
        s.url("")
    );
}

#[tokio::test]
async fn the_health_check_answers_ok_without_a_token() {
    let s = TestServer::start().await;
    let (status, body) = status_and_json(s.get("/api/v1/health").send().await.unwrap()).await;
    assert_eq!((status, body), (200, serde_json::json!({ "status": "ok" })));
}

#[tokio::test]
async fn the_health_check_answers_ok_with_the_web_app_too() {
    let s = with_app().await;
    let (status, body) = status_and_json(s.get("/api/v1/health").send().await.unwrap()).await;
    assert_eq!((status, body), (200, serde_json::json!({ "status": "ok" })));
}

#[tokio::test]
async fn the_root_serves_the_apps_index() {
    let s = with_app().await;
    let response = s.get("/").send().await.unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(
        header(&response, "content-type").as_deref(),
        Some("text/html")
    );
    assert_eq!(response.text().await.unwrap(), INDEX);
}

#[tokio::test]
async fn the_apps_assets_are_served_with_their_type() {
    let s = with_app().await;
    let response = s.get("/assets/app-1a2b.js").send().await.unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(
        header(&response, "content-type").as_deref(),
        Some("text/javascript")
    );
    assert_eq!(response.text().await.unwrap(), SCRIPT);
}

#[tokio::test]
async fn the_api_still_answers_beside_the_app() {
    let s = with_app().await;
    let token = s.new_player().await;
    let response = s.get_as("/api/v1/scenarios", &token).send().await.unwrap();
    assert_eq!(response.status(), 200);
}

#[tokio::test]
async fn unknown_paths_beside_the_app_are_the_apis_404() {
    let s = with_app().await;
    not_found(&s, s.get("/api/v1/nope"), "unknown API path").await;
    not_found(&s, s.get("/missing.js"), "missing file").await;
    not_found(&s, s.post("/"), "POST to the app").await;
    not_found(&s, s.delete("/api/v1/scenarios"), "unknown method").await;
}

#[tokio::test]
async fn without_web_dir_the_root_is_the_apis_404() {
    let s = TestServer::start().await;
    not_found(&s, s.get("/"), "root").await;
}

#[tokio::test]
async fn a_web_dir_without_an_index_stops_startup() {
    let error = match TestServer::try_start(Options::with_web(&[("app.js", SCRIPT)])).await {
        Ok(_) => panic!("started without index.html"),
        Err(error) => error,
    };
    match &error {
        StartupError::MissingWebApp(dir) => assert!(dir.ends_with("web"), "{dir:?}"),
        other => panic!("{other:?}"),
    }
    assert!(
        error.to_string().ends_with("web has no index.html"),
        "{error}"
    );
}

#[tokio::test]
async fn the_app_is_compressed_when_asked() {
    let s = TestServer::start_with(Options::with_web(&[("index.html", &INDEX.repeat(20))])).await;
    let response = s
        .get("/")
        .header("accept-encoding", "br")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(header(&response, "content-encoding").as_deref(), Some("br"));
}
