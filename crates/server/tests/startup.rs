//! Startup: loading `SCENARIOS_DIR` into the store, recording scenario versions, migrations,
//! and the checks that keep games replayable (DESIGN.md §6.6, §6.9).

mod common;

use common::{FIXTURE, Options, START_MS, SeedGame, TestServer, fixture_with, seq_uuid};
use scenario::ScenarioId;
use serde_json::json;
use server::{StartupError, StoreError};
use sha2::{Digest, Sha256};

fn versions(s: &TestServer) -> Vec<(String, u32, Vec<u8>, i64)> {
    s.db()
        .prepare(
            "SELECT scenario_id, version, content_hash, loaded_at FROM scenario_versions
             ORDER BY scenario_id, version",
        )
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn sha256(text: &str) -> Vec<u8> {
    Sha256::digest(text.as_bytes()).to_vec()
}

async fn start_error(files: &[(&str, &str)]) -> StartupError {
    match TestServer::try_start(Options::with_files(files)).await {
        Ok(_) => panic!(
            "started with {:?}",
            files.iter().map(|f| f.0).collect::<Vec<_>>()
        ),
        Err(e) => e,
    }
}

#[tokio::test]
async fn every_scenario_version_is_recorded_with_its_hash() {
    let v2 = fixture_with(|f| f["version"] = json!(2));
    let s = TestServer::start_with(Options::with_files(&[
        ("fixture/v1.json", FIXTURE),
        ("fixture/v2.json", &v2),
    ]))
    .await;
    assert_eq!(
        versions(&s),
        vec![
            ("fixture".into(), 1, sha256(FIXTURE), START_MS),
            ("fixture".into(), 2, sha256(&v2), START_MS),
        ]
    );
}

#[tokio::test]
async fn a_restart_keeps_when_each_version_was_first_loaded() {
    let s = TestServer::start().await;
    s.clock().advance(60_000);
    let v2 = fixture_with(|f| f["version"] = json!(2));
    s.write_scenario("fixture/v2.json", &v2);
    let s = s.restart().await;
    assert_eq!(
        versions(&s),
        vec![
            ("fixture".into(), 1, sha256(FIXTURE), START_MS),
            ("fixture".into(), 2, sha256(&v2), START_MS + 60_000),
        ]
    );
}

#[tokio::test]
async fn a_version_whose_file_changed_is_refused() {
    let s = TestServer::start().await;
    // Same scenario and version, different bytes: a frozen version was edited in place.
    s.write_scenario("fixture/v1.json", &format!("{FIXTURE}\n"));
    match s.try_restart().await {
        Err(StartupError::ChangedVersion { id, version }) => {
            assert_eq!((id, version), (ScenarioId::new("fixture"), 1));
        }
        Err(e) => panic!("wrong error: {e}"),
        Ok(_) => panic!("restarted with a changed version"),
    }
}

#[tokio::test]
async fn a_version_no_game_uses_may_be_withdrawn() {
    let v2 = fixture_with(|f| f["version"] = json!(2));
    let s = TestServer::start_with(Options::with_files(&[
        ("fixture/v1.json", FIXTURE),
        ("fixture/v2.json", &v2),
    ]))
    .await;
    s.remove_scenario("fixture/v1.json");
    s.restart().await;
}

#[tokio::test]
async fn a_version_a_game_is_pinned_to_must_stay_deployed() {
    let v2 = fixture_with(|f| f["version"] = json!(2));
    let s = TestServer::start_with(Options::with_files(&[
        ("fixture/v1.json", FIXTURE),
        ("fixture/v2.json", &v2),
    ]))
    .await;
    s.new_guest().await;
    s.seed_game(&SeedGame::on_fixture("g-1", &seq_uuid(1), &[]));
    s.remove_scenario("fixture/v1.json");
    match s.try_restart().await {
        Err(StartupError::MissingVersion { id, version }) => {
            assert_eq!((id, version), (ScenarioId::new("fixture"), 1));
        }
        Err(e) => panic!("wrong error: {e}"),
        Ok(_) => panic!("restarted without a pinned version"),
    }
}

#[tokio::test]
async fn an_empty_scenarios_dir_is_refused() {
    assert!(matches!(
        start_error(&[]).await,
        StartupError::Store(StoreError::Empty(_))
    ));
}

#[tokio::test]
async fn a_scenarios_dir_with_only_other_files_is_refused() {
    assert!(matches!(
        start_error(&[("README.md", "hello"), ("fixture/notes.txt", "hi")]).await,
        StartupError::Store(StoreError::Empty(_))
    ));
}

#[tokio::test]
async fn files_that_are_not_versions_are_ignored() {
    TestServer::start_with(Options::with_files(&[
        ("fixture/v1.json", FIXTURE),
        ("README.md", "not a scenario"),
        ("fixture/notes.txt", "not a scenario"),
        ("fixture/v1.json.bak", "{"),
        ("fixture/vx.json", "{"),
        ("fixture/1.json", "{"),
        ("fixture/old/v1.json", "{"),
    ]))
    .await;
}

#[tokio::test]
async fn a_file_in_the_wrong_folder_is_refused() {
    match start_error(&[("other/v1.json", FIXTURE)]).await {
        StartupError::Store(StoreError::Misplaced { path, id, version }) => {
            assert!(path.ends_with("other/v1.json"), "{path}");
            assert_eq!((id, version), (ScenarioId::new("fixture"), 1));
        }
        e => panic!("wrong error: {e}"),
    }
}

#[tokio::test]
async fn a_file_with_the_wrong_version_name_is_refused() {
    for name in ["fixture/v2.json", "fixture/v01.json"] {
        match start_error(&[(name, FIXTURE)]).await {
            StartupError::Store(StoreError::Misplaced { path, .. }) => {
                assert!(path.ends_with(name), "{path}");
            }
            e => panic!("wrong error for {name}: {e}"),
        }
    }
}

#[tokio::test]
async fn a_file_that_does_not_load_is_refused_with_its_path() {
    match start_error(&[("fixture/v1.json", "{")]).await {
        StartupError::Store(StoreError::Load { path, .. }) => {
            assert!(path.ends_with("fixture/v1.json"), "{path}");
        }
        e => panic!("wrong error: {e}"),
    }
}

#[tokio::test]
async fn a_missing_scenarios_dir_is_refused() {
    let s = TestServer::start().await;
    std::fs::remove_dir_all(s.scenarios_dir()).unwrap();
    assert!(matches!(
        s.try_restart().await,
        Err(StartupError::Store(StoreError::Io { .. }))
    ));
}

#[tokio::test]
async fn the_schema_has_the_storage_tables() {
    let s = TestServer::start().await;
    let tables: Vec<String> = s
        .db()
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        tables,
        [
            "accounts",
            "actions",
            "games",
            "players",
            "scenario_versions",
            "scores",
            "sessions"
        ]
    );
    let schema_version: i64 = s
        .db()
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(schema_version, 13);
}

#[tokio::test]
async fn migrations_run_once() {
    let s = TestServer::start().await;
    let s = s.restart().await;
    let schema_version: i64 = s
        .db()
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(schema_version, 13);
}

#[tokio::test]
async fn a_database_from_a_newer_server_is_refused() {
    let s = TestServer::start().await;
    s.db().pragma_update(None, "user_version", 14).unwrap();
    match s.try_restart().await {
        Err(StartupError::Db(server::db::DbError::TooNew(14))) => {}
        Err(e) => panic!("wrong error: {e}"),
        Ok(_) => panic!("started on a newer database"),
    }
}

/// Set the schema back to version `from`, undoing what later migrations did to the tables.
fn back_to(s: &TestServer, from: u32) {
    if from < 13 {
        s.db()
            .execute_batch("DROP TABLE scores; ALTER TABLE games DROP COLUMN first_day_ended_at;")
            .unwrap();
    }
    if (7..13).contains(&from) {
        s.db()
            .execute_batch(include_str!("../migrations/0007_debriefs.sql"))
            .unwrap();
    }
    if from < 12 {
        s.db()
            .execute_batch("ALTER TABLE games DROP COLUMN counts")
            .unwrap();
    }
    if from < 10 {
        s.db()
            .execute_batch("DROP INDEX sessions_player; DROP TABLE accounts;")
            .unwrap();
    }
    if from < 9 {
        s.db()
            .execute_batch(
                "PRAGMA foreign_keys = OFF;
                 CREATE TABLE old (id TEXT PRIMARY KEY, token_hash BLOB NOT NULL UNIQUE,
                     created_at INTEGER NOT NULL, last_seen_at INTEGER NOT NULL) STRICT;
                 INSERT INTO old SELECT p.id, s.token_hash, p.created_at, s.last_seen_at
                     FROM players p JOIN sessions s ON s.player_id = p.id;
                 DROP TABLE sessions;
                 DROP TABLE players;
                 ALTER TABLE old RENAME TO players;",
            )
            .unwrap();
    }
    s.db().pragma_update(None, "user_version", from).unwrap();
}

/// (players, games, actions) in `s`'s database.
fn counts(s: &TestServer) -> (i64, i64, i64) {
    let count = |table: &str| -> i64 {
        s.db()
            .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .unwrap()
    };
    (count("players"), count("games"), count("actions"))
}

/// The queue flow replaces the day's batch (DECISIONS.md, "Contract (M0)"), so a game from any
/// earlier schema starts over, and nobody loses their identity.
#[tokio::test]
async fn migrating_from_any_earlier_schema_clears_games_and_keeps_players() {
    for from in 1..=12 {
        let s = TestServer::start().await;
        s.new_guest().await;
        let old = [json!({ "type": "end_day", "decisions": [] })];
        s.seed_game(&SeedGame::on_fixture("g-1", &seq_uuid(1), &old));
        assert_eq!(counts(&s), (1, 1, 1));
        back_to(&s, from);
        let s = s.restart().await;
        assert_eq!(counts(&s), (1, 0, 0), "from {from}");
    }
}

/// Games on a withdrawn case version go before the server checks that every version is deployed.
#[tokio::test]
async fn migration_13_lets_the_old_case_files_be_withdrawn() {
    let v2 = fixture_with(|f| f["version"] = json!(2));
    let s = TestServer::start().await;
    let token = s.new_account(Some("ada@example.com")).await;
    s.seed_game(&SeedGame::on_fixture("g-1", &seq_uuid(1), &[]));
    s.db().execute("UPDATE games SET counts = 1", []).unwrap();
    back_to(&s, 12);
    s.db()
        .execute(
            "INSERT INTO debriefs (game_id, status, updated_at) VALUES ('g-1', 'not_needed', 0)",
            [],
        )
        .unwrap();
    s.remove_scenario("fixture/v1.json");
    s.write_scenario("fixture/v2.json", &v2);
    let s = s.restart().await;
    assert_eq!(counts(&s), (1, 0, 0));
    // The player is still signed in, and can start the case again.
    let account = s.get_as("/api/v1/account", &token).send().await.unwrap();
    assert_eq!(account.status(), 200);
    let started = s
        .post("/api/v1/scenarios/fixture/games")
        .bearer_auth(&token);
    assert_eq!(started.send().await.unwrap().status(), 201);
}

/// A migration runs with foreign keys off, so what it leaves is checked before it's kept.
#[tokio::test]
async fn a_migration_that_leaves_broken_references_is_refused() {
    let s = TestServer::start().await;
    s.new_guest().await;
    s.seed_game(&SeedGame::on_fixture("g-1", &seq_uuid(1), &[]));
    back_to(&s, 12);
    // The guest's session outlives its player.
    s.db()
        .execute_batch("PRAGMA foreign_keys = OFF; DELETE FROM players; PRAGMA foreign_keys = ON;")
        .unwrap();
    match s.try_restart().await {
        Err(StartupError::Db(server::db::DbError::BrokenReferences(1))) => {}
        Err(e) => panic!("wrong error: {e}"),
        Ok(_) => panic!("started on a broken database"),
    }
}

#[tokio::test]
async fn migrating_to_sessions_keeps_every_token() {
    let s = TestServer::start().await;
    let token = s.new_guest().await;
    // Seen 5 s after it was created: a session keeps both times.
    s.clock().advance(5_000);
    assert_eq!(
        s.get_as("/api/v1/scenarios", &token)
            .send()
            .await
            .unwrap()
            .status(),
        200
    );
    back_to(&s, 8);
    let s = s.restart().await;
    let session: (String, i64, i64) = s
        .db()
        .query_row(
            "SELECT player_id, created_at, last_seen_at FROM sessions",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(session, (seq_uuid(1), START_MS, START_MS + 5_000));
    let response = s.get_as("/api/v1/scenarios", &token).send().await.unwrap();
    assert_eq!(response.status(), 200);
}

#[tokio::test]
async fn after_the_sessions_migration_games_still_belong_to_real_players() {
    let s = TestServer::start().await;
    s.new_guest().await;
    back_to(&s, 8);
    let s = s.restart().await;
    let columns: Vec<String> = s
        .db()
        .prepare("SELECT name FROM pragma_table_info('players')")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(columns, ["id", "created_at"]);
    let orphan = s.db().execute(
        "INSERT INTO games (id, player_id, scenario_id, scenario_version, created_at, last_action_at)
         VALUES ('g-2', 'nobody', 'fixture', 1, 0, 0)",
        [],
    );
    assert!(orphan.is_err());
}

#[tokio::test]
async fn games_are_unique_per_player_and_scenario() {
    let s = TestServer::start().await;
    s.new_guest().await;
    let player = seq_uuid(1);
    s.seed_game(&SeedGame::on_fixture("g-1", &player, &[]));
    let second = s.db().execute(
        "INSERT INTO games (id, player_id, scenario_id, scenario_version, created_at, last_action_at)
         VALUES ('g-2', ?1, 'fixture', 1, 0, 0)",
        [&player],
    );
    assert!(second.is_err());
}

#[tokio::test]
async fn a_broken_database_is_refused() {
    let s = TestServer::start().await;
    s.db()
        .execute_batch("DROP TABLE actions; DROP TABLE games")
        .unwrap();
    assert!(matches!(
        s.try_restart().await,
        Err(StartupError::Db(server::db::DbError::Sqlite(_)))
    ));
}
