//! Starting over (DESIGN.md §6.4): `DELETE /api/v1/games/{id}` deletes the player's game and its
//! actions and score, so the case can be started again. Anyone may start practice over, and only a tester a
//! ranked case.

mod common;

use common::actions::{give_up, play, start_day};
use common::{
    FIXTURE, Options, TestServer, error_body, header, practice_fixture, seq_uuid, status_and_json,
};
use reqwest::Response;
use serde_json::Value;

const TESTER: &str = "ada@example.com";

/// A server on the ranked fixture, and a tester with game `g-1` on it, seeded with `actions`.
async fn testers_game(actions: &[Value]) -> (TestServer, String) {
    let s = TestServer::start_with(Options {
        testers: Some(TESTER.into()),
        ..Options::default()
    })
    .await;
    let token = s.new_account(Some(TESTER)).await;
    s.seed_game(&common::SeedGame::on_fixture("g-1", &seq_uuid(1), actions));
    (s, token)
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

fn forbidden() -> (u16, Value) {
    let message = "A ranked case can't be started over.";
    (403, error_body("forbidden", message))
}

/// (games, actions, scores) rows in the database.
fn rows(s: &TestServer) -> (u32, u32, u32) {
    let db = s.db();
    let count = |table: &str| {
        db.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .unwrap()
    };
    (count("games"), count("actions"), count("scores"))
}

async fn get_status(s: &TestServer, token: &str, path: &str) -> u16 {
    let response = s.get_as(path, token).send().await.unwrap();
    response.status().as_u16()
}

#[tokio::test]
async fn a_playing_game_is_deleted_with_its_actions() {
    let (s, token) = testers_game(&[start_day()]).await;
    assert_eq!(rows(&s), (1, 1, 0));
    let response = delete(&s, &token, "g-1").await;
    assert_eq!(response.status(), 204);
    assert_eq!(response.text().await.unwrap(), "");
    assert_eq!(rows(&s), (0, 0, 0));
    assert_eq!(get_status(&s, &token, "/api/v1/games/g-1").await, 404);
    assert_eq!(
        get_status(&s, &token, "/api/v1/games/g-1/debrief").await,
        404
    );
}

#[tokio::test]
async fn an_ended_game_is_deleted_with_its_score_and_the_case_can_be_started_again() {
    let (s, token) = testers_game(&[]).await;
    let ended = play(&s, &token, "g-1", &[start_day(), give_up()]).await;
    assert_eq!(ended.status(), 200);
    assert_eq!(rows(&s), (1, 2, 1));
    assert_eq!(delete(&s, &token, "g-1").await.status(), 204);
    assert_eq!(rows(&s), (0, 0, 0));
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
    let (s, token) = testers_game(&[]).await;
    assert_eq!(delete(&s, &token, "g-1").await.status(), 204);
    assert_eq!(
        status_and_json(delete(&s, &token, "g-1").await).await,
        not_found()
    );
}

#[tokio::test]
async fn someone_elses_game_is_404_and_stays_even_for_a_tester() {
    let (s, tester) = testers_game(&[]).await;
    let owner = s.new_player().await; // UUID 2
    s.seed_game(&common::SeedGame::on_fixture(
        "g-2",
        &seq_uuid(2),
        &[start_day()],
    ));
    assert_eq!(
        status_and_json(delete(&s, &tester, "g-2").await).await,
        not_found()
    );
    assert_eq!(rows(&s), (2, 1, 0));
    assert_eq!(get_status(&s, &owner, "/api/v1/games/g-2").await, 200);
}

#[tokio::test]
async fn deleting_needs_a_session() {
    let (s, _) = testers_game(&[]).await;
    let response = s.delete("/api/v1/games/g-1").send().await.unwrap();
    assert_eq!(response.status(), 401);
    assert_eq!(rows(&s), (1, 0, 0));
}

#[tokio::test]
async fn a_ranked_game_stays_for_a_signed_in_player() {
    let s = TestServer::start().await;
    let token = s.player_with_seeded_game(&[start_day()]).await;
    assert_eq!(
        status_and_json(delete(&s, &token, "g-1").await).await,
        forbidden()
    );
    assert_eq!(rows(&s), (1, 1, 0));
    assert_eq!(get_status(&s, &token, "/api/v1/games/g-1").await, 200);
}

#[tokio::test]
async fn a_ranked_game_stays_for_a_guest() {
    let s = TestServer::start().await;
    let token = s.new_guest().await;
    s.seed_game(&common::SeedGame::on_fixture("g-1", &seq_uuid(1), &[]));
    assert_eq!(
        status_and_json(delete(&s, &token, "g-1").await).await,
        forbidden()
    );
    assert_eq!(rows(&s), (1, 0, 0));
}

/// The case's newest version is guided, and the guest's game is on the one before.
#[tokio::test]
async fn a_guest_starts_practice_over_from_a_version_before_it_was_guided() {
    let guided = practice_fixture().replacen("\"version\": 1", "\"version\": 2", 1);
    let s = TestServer::start_with(Options::with_files(&[
        ("fixture/v1.json", FIXTURE),
        ("fixture/v2.json", &guided),
    ]))
    .await;
    let token = s.new_guest().await;
    s.seed_game(&common::SeedGame::on_fixture(
        "g-1",
        &seq_uuid(1),
        &[start_day()],
    ));
    assert_eq!(delete(&s, &token, "g-1").await.status(), 204);
    assert_eq!(rows(&s), (0, 0, 0));
}

#[tokio::test]
async fn a_database_failure_while_deleting_is_a_server_error() {
    let (s, token) = testers_game(&[]).await;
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
    assert_eq!(rows(&s), (1, 0, 0));
}
