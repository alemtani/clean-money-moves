//! `GET /metrics`: how many requests each endpoint gets, how they end and how long they take, and
//! how long a score takes after its game.

mod common;

use std::time::Duration;

use common::actions::{act, file_sar, key};
use common::google::{Answer, GoogleStub, REDIRECT, VERIFIER};
use common::jev::JevStub;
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

/// (Rounds that got every credit, rounds that failed).
async fn rounds(s: &TestServer) -> (f64, f64) {
    let count = async |result| {
        let series = format!("grading_rounds_total{{result=\"{result}\"}}");
        value(s, &series).await.unwrap()
    };
    (count("ready").await, count("failed").await)
}

/// (How many scores came in, the seconds they took in all).
async fn scores(s: &TestServer) -> (f64, f64) {
    (
        value(s, "score_wait_seconds_count").await.unwrap(),
        value(s, "score_wait_seconds_sum").await.unwrap(),
    )
}

/// A game that has just ended with E reported, which Jev has to grade.
async fn just_ended(jev: &JevStub) -> TestServer {
    let s = TestServer::start_with(Options::with_jev(jev.url())).await;
    let token = s.player_with_seeded_game(&[]).await;
    let sar = file_sar("E", "strangers pay in once");
    let response = act(&s, &token, "g-1", "\"v0\"", &key(1), &sar).await;
    assert_eq!(response.status(), 200);
    s
}

/// Wait until `n` scores are in.
async fn wait_for_scores(s: &TestServer, n: f64) {
    for _ in 0..200 {
        if scores(s).await.0 >= n {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the score never came in");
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

#[tokio::test]
async fn before_any_game_ends_the_scoring_counts_are_there_and_0() {
    let s = TestServer::start().await;
    assert_eq!(rounds(&s).await, (0.0, 0.0));
    assert_eq!(scores(&s).await, (0.0, 0.0));
}

#[tokio::test]
async fn a_score_is_timed_from_the_end_of_its_game() {
    let jev = JevStub::start().await;
    jev.hold();
    let s = just_ended(&jev).await;
    jev.wait_for(1).await;
    assert_eq!(scores(&s).await, (0.0, 0.0));
    s.clock().advance(1_500);
    jev.release();
    wait_for_scores(&s, 1.0).await;
    assert_eq!(scores(&s).await, (1.0, 1.5));
    assert_eq!(rounds(&s).await, (1.0, 0.0));
    // The target (DESIGN.md §3) is 2 s, so that's one of the buckets.
    let within = async |le| value(&s, &format!("score_wait_seconds_bucket{{le=\"{le}\"}}")).await;
    assert_eq!(
        (within("1").await, within("2").await),
        (Some(0.0), Some(1.0))
    );
}

/// The first round fails, and the sweeper grades it again 10 s later.
#[tokio::test]
async fn a_score_that_needed_a_second_round_took_the_whole_wait() {
    let jev = JevStub::start().await;
    jev.fail(true);
    let s = just_ended(&jev).await;
    jev.wait_for(1).await;
    assert_eq!(rounds(&s).await, (0.0, 1.0));
    assert_eq!(scores(&s).await, (0.0, 0.0));
    jev.fail(false);
    s.clock().advance(10_000);
    wait_for_scores(&s, 1.0).await;
    assert_eq!(scores(&s).await, (1.0, 10.0));
    assert_eq!(rounds(&s).await, (1.0, 1.0));
}

/// The first round is still waiting when its lease runs out (twice the 5 s timeout), so the sweeper
/// starts another. Both get their credits, and only the second one's score is stored.
#[tokio::test]
async fn a_round_that_was_taken_over_times_no_score() {
    let jev = JevStub::start().await;
    jev.hold();
    let s = just_ended(&jev).await;
    jev.wait_for(1).await;
    s.clock().advance(10_000);
    jev.wait_for(2).await;
    jev.release();
    for _ in 0..200 {
        if rounds(&s).await.0 >= 2.0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(rounds(&s).await, (2.0, 0.0));
    wait_for_scores(&s, 1.0).await;
    assert_eq!(scores(&s).await, (1.0, 10.0));
}
