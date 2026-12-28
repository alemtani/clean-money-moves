//! Startup: loading `SCENARIOS_DIR` into the store, recording scenario versions, migrations,
//! and the checks that keep games replayable (DESIGN.md §6.6, §6.9).

mod common;

use common::{FIXTURE, Options, START_MS, SeedGame, TestServer, fixture_with, seq_uuid};
use scenario::ScenarioId;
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
    let v2 = fixture_with(|f| f["version"] = serde_json::json!(2));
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
    let v2 = fixture_with(|f| f["version"] = serde_json::json!(2));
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
    let v2 = fixture_with(|f| f["version"] = serde_json::json!(2));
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
    let v2 = fixture_with(|f| f["version"] = serde_json::json!(2));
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
            "debriefs",
            "games",
            "players",
            "scenario_versions",
            "sessions"
        ]
    );
    let schema_version: i64 = s
        .db()
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(schema_version, 12);
}

#[tokio::test]
async fn migrations_run_once() {
    let s = TestServer::start().await;
    let s = s.restart().await;
    let schema_version: i64 = s
        .db()
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(schema_version, 12);
}

#[tokio::test]
async fn a_database_from_a_newer_server_is_refused() {
    let s = TestServer::start().await;
    s.db().pragma_update(None, "user_version", 13).unwrap();
    match s.try_restart().await {
        Err(StartupError::Db(server::db::DbError::TooNew(13))) => {}
        Err(e) => panic!("wrong error: {e}"),
        Ok(_) => panic!("started on a newer database"),
    }
}

/// A database at schema version `from`, holding one player with one game, restarted.
async fn migrated_from(from: u32) -> TestServer {
    let s = TestServer::start().await;
    s.new_guest().await;
    let player = seq_uuid(1);
    s.seed_game(&SeedGame::on_fixture(
        "g-1",
        &player,
        &[r#"{"type":"end_day"}"#],
    ));
    back_to(&s, from);
    s.restart().await
}

/// Set the schema back to version `from`, undoing what later migrations did to the tables.
fn back_to(s: &TestServer, from: u32) {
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
    if from < 7 {
        s.db().execute("DROP TABLE debriefs", []).unwrap();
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

#[tokio::test]
async fn migrating_to_scenario_format_4_wipes_games_but_keeps_players() {
    // Format 4 adds alerts; until the senior analyst game ships, a format change wipes games
    // instead of upgrading them (DECISIONS.md, "Contract (M0)").
    let s = migrated_from(3).await;
    assert_eq!(counts(&s), (1, 0, 0));
}

#[tokio::test]
async fn migrating_to_scenario_format_5_wipes_games_but_keeps_players() {
    // Format 5 adds each client's reason criteria, and the loader drops format 4.
    let s = migrated_from(4).await;
    assert_eq!(counts(&s), (1, 0, 0));
}

#[tokio::test]
async fn migrating_to_scenario_format_6_wipes_games_but_keeps_players() {
    // Format 6 adds rulebook 2's alert rules, and the loader drops format 5.
    let s = migrated_from(5).await;
    assert_eq!(counts(&s), (1, 0, 0));
}

/// One player at schema version `from` with game `g-28` on scenario 28 and `g-other` on the
/// fixture, each with one action, restarted.
async fn migrated_with_two_cases(from: u32) -> TestServer {
    let scenario_28 = fixture_with(|f| f["id"] = serde_json::json!("28"));
    let s = TestServer::start_with(Options::with_files(&[
        ("fixture/v1.json", FIXTURE),
        ("28/v1.json", &scenario_28),
    ]))
    .await;
    s.new_guest().await;
    let player = seq_uuid(1);
    let end_day = &[r#"{"type":"end_day"}"#];
    s.seed_game(&SeedGame::on_fixture("g-other", &player, end_day));
    s.seed_game(&SeedGame {
        scenario_id: "28",
        ..SeedGame::on_fixture("g-28", &player, end_day)
    });
    back_to(&s, from);
    s.restart().await
}

#[tokio::test]
async fn migrating_to_debriefs_keeps_every_game() {
    // Migration 7 only adds the debriefs table: scenario 28's game goes through it and every
    // later migration.
    let s = migrated_with_two_cases(6).await;
    assert_eq!(game_ids(&s, "SELECT id FROM games"), ["g-28"]);
}

#[tokio::test]
async fn migration_8_clears_every_case_but_scenario_28() {
    let s = migrated_with_two_cases(7).await;
    assert_eq!(counts(&s), (1, 1, 1));
    assert_eq!(game_ids(&s, "SELECT id FROM games"), ["g-28"]);
    assert_eq!(game_ids(&s, "SELECT game_id FROM actions"), ["g-28"]);
}

#[tokio::test]
async fn migration_8_clears_debriefs_with_their_games() {
    let scenario_28 = fixture_with(|f| f["id"] = serde_json::json!("28"));
    let s = TestServer::start_with(Options::with_files(&[
        ("fixture/v1.json", FIXTURE),
        ("28/v1.json", &scenario_28),
    ]))
    .await;
    s.new_guest().await;
    let player = seq_uuid(1);
    s.seed_game(&SeedGame::on_fixture("g-other", &player, &[]));
    s.seed_game(&SeedGame {
        scenario_id: "28",
        ..SeedGame::on_fixture("g-28", &player, &[])
    });
    for id in ["g-other", "g-28"] {
        s.db()
            .execute(
                "INSERT INTO debriefs (game_id, status, updated_at) VALUES (?1, 'not_needed', 0)",
                [id],
            )
            .unwrap();
    }
    back_to(&s, 7);
    let s = s.restart().await;
    assert_eq!(game_ids(&s, "SELECT game_id FROM debriefs"), ["g-28"]);
}

/// Each case's older versions leave the deployed directory with migration 11, so the games pinned
/// to them go, with their actions and debriefs. The newest version's games stay, whichever case.
#[tokio::test]
async fn migration_11_clears_the_games_on_replaced_versions() {
    let v2 = fixture_with(|f| f["version"] = serde_json::json!(2));
    let scenario_28 = fixture_with(|f| f["id"] = serde_json::json!("28"));
    let s = TestServer::start_with(Options::with_files(&[
        ("fixture/v1.json", FIXTURE),
        ("fixture/v2.json", &v2),
        ("28/v1.json", &scenario_28),
    ]))
    .await;
    s.new_guest().await;
    s.new_guest().await;
    let end_day = &[r#"{"type":"end_day","decisions":[]}"#];
    let (one, two) = (seq_uuid(1), seq_uuid(2));
    s.seed_game(&SeedGame::on_fixture("g-old", &one, end_day));
    s.seed_game(&SeedGame {
        version: 2,
        ..SeedGame::on_fixture("g-newest", &two, end_day)
    });
    s.seed_game(&SeedGame {
        scenario_id: "28",
        ..SeedGame::on_fixture("g-only-version", &one, end_day)
    });
    for id in ["g-old", "g-newest", "g-only-version"] {
        s.db()
            .execute(
                "INSERT INTO debriefs (game_id, status, updated_at) VALUES (?1, 'not_needed', 0)",
                [id],
            )
            .unwrap();
    }
    back_to(&s, 10);
    s.remove_scenario("fixture/v1.json");
    let s = s.restart().await;
    let kept = ["g-newest", "g-only-version"];
    assert_eq!(game_ids(&s, "SELECT id FROM games ORDER BY id"), kept);
    for table in ["actions", "debriefs"] {
        let query = format!("SELECT game_id FROM {table} ORDER BY game_id");
        assert_eq!(game_ids(&s, &query), kept, "{table}");
    }
    assert_eq!(counts(&s), (2, 2, 2));
}

#[tokio::test]
async fn no_game_from_before_migration_12_counts() {
    let s = migrated_from(11).await;
    assert_eq!(counts(&s), (1, 1, 1));
    assert_eq!(
        game_ids(&s, "SELECT id FROM games WHERE counts = 0"),
        ["g-1"]
    );
}

/// The game IDs `query` selects from `s`'s database.
fn game_ids(s: &TestServer, query: &str) -> Vec<String> {
    s.db()
        .prepare(query)
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

#[tokio::test]
async fn migrating_to_sessions_keeps_every_game_and_token() {
    let s = TestServer::start().await;
    let token = s.new_guest().await;
    s.seed_game(&SeedGame::on_fixture(
        "g-1",
        &seq_uuid(1),
        &[r#"{"type":"end_day","decisions":[]}"#],
    ));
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
    assert_eq!(counts(&s), (1, 1, 1));
    let session: (String, i64, i64) = s
        .db()
        .query_row(
            "SELECT player_id, created_at, last_seen_at FROM sessions",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(session, (seq_uuid(1), START_MS, START_MS + 5_000));
    let response = s.get_as("/api/v1/games/g-1", &token).send().await.unwrap();
    assert_eq!(response.status(), 200);
}

#[tokio::test]
async fn after_the_sessions_migration_games_still_belong_to_real_players() {
    let s = migrated_from(8).await;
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
async fn a_migration_that_would_leave_a_game_without_its_player_is_refused() {
    let s = TestServer::start().await;
    s.new_guest().await;
    s.seed_game(&SeedGame::on_fixture("g-1", &seq_uuid(1), &[]));
    back_to(&s, 8);
    s.db()
        .execute_batch("PRAGMA foreign_keys = OFF; DELETE FROM players;")
        .unwrap();
    match s.try_restart().await {
        Err(StartupError::Db(server::db::DbError::BrokenReferences(1))) => {}
        Err(e) => panic!("wrong error: {e}"),
        Ok(_) => panic!("started with a game that belongs to nobody"),
    }
}

#[tokio::test]
async fn migrating_to_five_clients_wipes_games_but_keeps_players() {
    let s = migrated_from(1).await;
    assert_eq!(counts(&s), (1, 0, 0));
}

#[tokio::test]
async fn migrating_to_day_batches_wipes_games_but_keeps_players() {
    let s = TestServer::start().await;
    s.new_guest().await;
    let player = seq_uuid(1);
    s.seed_game(&SeedGame::on_fixture(
        "g-1",
        &player,
        &[r#"{"type":"file_sar","client":"C","reason":null}"#],
    ));
    back_to(&s, 2);
    let s = s.restart().await;
    let count = |table: &str| -> i64 {
        s.db()
            .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .unwrap()
    };
    assert_eq!(
        (count("players"), count("games"), count("actions")),
        (1, 0, 0)
    );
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

/// The sweeper's look for unfinished rounds (every 10 s) reads an index of the pending and failed
/// rows only, not the whole table.
#[tokio::test]
async fn the_sweeper_finds_unfinished_rounds_through_an_index() {
    let s = TestServer::start().await;
    let plan: Vec<String> = s
        .db()
        .prepare(
            "EXPLAIN QUERY PLAN
             SELECT g.id FROM debriefs d JOIN games g ON g.id = d.game_id
             WHERE d.status IN ('pending', 'failed')",
        )
        .unwrap()
        .query_map([], |r| r.get(3))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert!(
        plan.iter().any(|step| step.contains("debriefs_unfinished")),
        "{plan:?}"
    );
}
