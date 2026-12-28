//! Games already saved keep working (DECISIONS.md, "Contract (M0)"): every game in
//! `fixtures/saved-games/` still opens as it stood, and plays on if it hasn't ended, on its own
//! frozen case file, with a newer version of the case deployed beside it.

mod common;

use std::path::{Path, PathBuf};

use common::actions::{act, end_day};
use common::{Options, SeedGame, TestServer, seq_uuid, status_and_json};
use serde::Deserialize;
use serde_json::{Value, json};

/// One entry of a `games.json`.
#[derive(Deserialize)]
struct SavedGame {
    name: String,
    actions: Vec<Value>,
    status: String,
    day: u8,
    outcome: Option<String>,
}

/// The folders of `fixtures/saved-games/`, one per format.
fn folders() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/saved-games");
    std::fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_dir())
        .collect()
}

/// What `games.json` says of a game's status: its state, the last day shown and its outcome.
fn standing(view: &Value) -> Value {
    let status = &view["status"];
    let day = if status["state"] == "ended" {
        &status["last_day"]
    } else {
        &status["day"]
    };
    json!([status["state"], day, status["outcome"]])
}

/// Store `game` as the only game on `scenario`, deploy a newer version, open the game and, if it's
/// still in play, end a day.
async fn assert_still_works(scenario: &str, game: &SavedGame) {
    let s = TestServer::start_with(Options::with_files(&[("fixture/v1.json", scenario)])).await;
    let token = s.new_player().await;
    let actions: Vec<String> = game.actions.iter().map(Value::to_string).collect();
    let actions: Vec<&str> = actions.iter().map(String::as_str).collect();
    s.seed_game(&SeedGame::on_fixture("g-1", &seq_uuid(1), &actions));
    s.write_scenario(
        "fixture/v2.json",
        &common::fixture_with(|f| {
            f["version"] = json!(2);
        }),
    );
    let s = s.restart().await;

    let view = s.get_as("/api/v1/games/g-1", &token).send().await.unwrap();
    let (status, view) = status_and_json(view).await;
    assert_eq!(status, 200, "{}", game.name);
    assert_eq!(
        standing(&view),
        json!([game.status, game.day, game.outcome]),
        "{}",
        game.name
    );

    let debrief = s.get_as("/api/v1/games/g-1/debrief", &token);
    let expected = if game.status == "ended" { 200 } else { 409 };
    assert_eq!(
        debrief.send().await.unwrap().status(),
        expected,
        "{}'s debrief",
        game.name
    );

    if game.status == "playing" {
        let tag = format!("\"v{}\"", game.actions.len());
        let played = act(&s, &token, "g-1", &tag, &seq_uuid(99), &end_day()).await;
        assert_eq!(played.status(), 200, "{}'s next day", game.name);
    }
}

#[tokio::test]
async fn every_saved_game_still_opens_as_it_stood_and_plays_on() {
    let folders = folders();
    assert!(!folders.is_empty());
    for folder in folders {
        let read = |file| std::fs::read_to_string(folder.join(file)).unwrap();
        let games: Vec<SavedGame> = serde_json::from_str(&read("games.json")).unwrap();
        assert!(!games.is_empty(), "{}", folder.display());
        for game in &games {
            assert_still_works(&read("scenario.json"), game).await;
        }
    }
}
