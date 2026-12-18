//! The dev reset (DESIGN.md §6.4, §4 "Developer testing"): `DELETE /api/v1/games/{id}`, routed
//! only in dev mode. It discards the player's game and its actions, so the case can be started
//! again. Without dev mode the route doesn't exist: `404`, like any unknown route (DECISIONS.md).

mod common;

use common::{Options, TestServer, error_body, header, seq_uuid, status_and_json};
use reqwest::Response;
use serde_json::Value;

const END_DAY: &str = r#"{"type":"end_day","decisions":[]}"#;
const GIVE_UP: &str = r#"{"type":"give_up"}"#;

async fn dev_server() -> TestServer {
    TestServer::start_with(Options {
        dev_mode: true,
        ..Options::default()
    })
    .await
}

async fn delete(s: &TestServer, token: &str, id: &str) -> Response {
    s.delete(&format!("/api/v1/games/{id}"))
        .bearer_auth(token)
        .send()
        .await
        .unwrap()
}

fn not_found() -> (u16, Value) {
    (404, error_body("not_found", "not found"))
}

/// (games, actions) rows in the database.
fn rows(s: &TestServer) -> (u32, u32) {
    let db = s.db();
    let count = |table: &str| {
        db.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .unwrap()
    };
    (count("games"), count("actions"))
}

async fn get_status(s: &TestServer, token: &str, path: &str) -> u16 {
    s.get_as(path, token)
        .send()
        .await
        .unwrap()
        .status()
        .as_u16()
}

#[tokio::test]
async fn a_playing_game_is_deleted_with_its_actions() {
    let s = dev_server().await;
    let token = s.player_with_seeded_game(&[END_DAY]).await;
    assert_eq!(rows(&s), (1, 1));
    let response = delete(&s, &token, "g-1").await;
    assert_eq!(response.status(), 204);
    assert_eq!(response.text().await.unwrap(), "");
    assert_eq!(rows(&s), (0, 0));
    assert_eq!(get_status(&s, &token, "/api/v1/games/g-1").await, 404);
    assert_eq!(
        get_status(&s, &token, "/api/v1/games/g-1/debrief").await,
        404
    );
}

#[tokio::test]
async fn an_ended_game_is_deleted_and_the_case_can_be_started_again() {
    let s = dev_server().await;
    let token = s.player_with_seeded_game(&[END_DAY, GIVE_UP]).await;
    assert_eq!(delete(&s, &token, "g-1").await.status(), 204);
    assert_eq!(rows(&s), (0, 0));
    let started = s
        .post("/api/v1/scenarios/fixture/games")
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert_eq!(started.status(), 201);
    // UUID 1 is the player's; the new game is UUID 2.
    let location = format!("/api/v1/games/{}", seq_uuid(2));
    assert_eq!(header(&started, "location"), Some(location));
}

#[tokio::test]
async fn deleting_twice_is_404_the_second_time() {
    let s = dev_server().await;
    let token = s.player_with_seeded_game(&[]).await;
    assert_eq!(delete(&s, &token, "g-1").await.status(), 204);
    assert_eq!(
        status_and_json(delete(&s, &token, "g-1").await).await,
        not_found()
    );
}

#[tokio::test]
async fn someone_elses_game_is_404_and_stays() {
    let s = dev_server().await;
    let owner = s.player_with_seeded_game(&[END_DAY]).await;
    let other = s.new_player().await;
    assert_eq!(
        status_and_json(delete(&s, &other, "g-1").await).await,
        not_found()
    );
    assert_eq!(rows(&s), (1, 1));
    assert_eq!(get_status(&s, &owner, "/api/v1/games/g-1").await, 200);
}

#[tokio::test]
async fn deleting_needs_a_player_token() {
    let s = dev_server().await;
    s.player_with_seeded_game(&[]).await;
    let response = s.delete("/api/v1/games/g-1").send().await.unwrap();
    assert_eq!(response.status(), 401);
    assert_eq!(rows(&s), (1, 0));
}

/// The app shows its "Discard game" button only when the case list says dev mode is on.
#[tokio::test]
async fn the_case_list_says_dev_mode_is_on() {
    let s = dev_server().await;
    let token = s.new_player().await;
    let response = s.get_as("/api/v1/scenarios", &token).send().await.unwrap();
    let (status, body) = status_and_json(response).await;
    assert_eq!(status, 200);
    assert_eq!(body["dev_mode"], Value::Bool(true));
}

#[tokio::test]
async fn without_dev_mode_there_is_no_delete_route() {
    let s = TestServer::start().await;
    let token = s.player_with_seeded_game(&[END_DAY]).await;
    assert_eq!(
        status_and_json(delete(&s, &token, "g-1").await).await,
        not_found()
    );
    assert_eq!(rows(&s), (1, 1));
    assert_eq!(get_status(&s, &token, "/api/v1/games/g-1").await, 200);
}

#[tokio::test]
async fn a_database_failure_while_deleting_is_a_server_error() {
    let s = dev_server().await;
    let token = s.player_with_seeded_game(&[]).await;
    s.db()
        .execute_batch(
            "CREATE TRIGGER no_delete BEFORE DELETE ON games BEGIN SELECT RAISE(ABORT, 'no'); END",
        )
        .unwrap();
    let response = delete(&s, &token, "g-1").await;
    assert_eq!(
        status_and_json(response).await,
        (500, error_body("internal", "internal error"))
    );
    assert_eq!(rows(&s), (1, 0));
}
