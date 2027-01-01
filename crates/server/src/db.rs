//! SQLite storage (DESIGN.md §6.6): one connection behind a mutex, used through
//! [`Db::call`] on a blocking thread, the schema's migrations, and the queries.

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use rusqlite::{Connection, OptionalExtension, named_params, params};
use scenario::ScenarioId;
use thiserror::Error;

use game::GameId;
use game::view::Score;

use crate::auth::{PlayerId, TokenHash};
use crate::store::ContentHash;

pub mod accounts;

/// The schema's migrations, one file each in `crates/server/migrations/`, applied in order.
/// `PRAGMA user_version` counts the ones applied. They're compiled into the binary, so a
/// deployed server never depends on finding files at run time. Never edit one once it has
/// shipped; add the next numbered file and list it here.
const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/0001_init.sql"),
    include_str!("../migrations/0002_senior_analyst.sql"),
    include_str!("../migrations/0003_decision_batch.sql"),
    include_str!("../migrations/0004_alerts.sql"),
    include_str!("../migrations/0005_reason_criteria.sql"),
    include_str!("../migrations/0006_alert_rules.sql"),
    include_str!("../migrations/0007_debriefs.sql"),
    include_str!("../migrations/0008_restart_ranked_cases.sql"),
    include_str!("../migrations/0009_sessions.sql"),
    include_str!("../migrations/0010_accounts.sql"),
    include_str!("../migrations/0011_restart_old_versions.sql"),
    include_str!("../migrations/0012_ranked_games.sql"),
    include_str!("../migrations/0013_queue_flow.sql"),
];

#[derive(Debug, Error)]
pub enum DbError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error("the database is at schema version {0}, newer than this server knows")]
    TooNew(u32),
    #[error("a migration left {0} rows pointing at rows that don't exist")]
    BrokenReferences(usize),
    #[error("a database task failed: {0}")]
    Task(String),
}

/// The server's one connection. It's closed when the last clone is dropped: after a graceful
/// shutdown, when `serve` returns and the router holding the app state goes with it. SQLite then
/// checkpoints the write-ahead log into the database file and removes the `-wal` and `-shm` files.
#[derive(Clone)]
pub struct Db(Arc<Mutex<Connection>>);

impl Db {
    /// Open (or create) the database at `path` and bring its schema up to date.
    pub fn open(path: &Path) -> Result<Db, DbError> {
        let mut conn = Connection::open(path)?;
        conn.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))?;
        // Off while migrating, so a table can be rebuilt without its rows' children cascading
        // away. It can't change inside a transaction.
        conn.pragma_update(None, "foreign_keys", "OFF")?;
        migrate(&mut conn)?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        Ok(Db(Arc::new(Mutex::new(conn))))
    }

    /// Run `f` on the connection, on a blocking thread.
    pub async fn call<R, F>(&self, f: F) -> Result<R, DbError>
    where
        R: Send + 'static,
        F: FnOnce(&mut Connection) -> rusqlite::Result<R> + Send + 'static,
    {
        self.try_call(move |conn| Ok(f(conn)?)).await
    }

    /// Like [`Db::call`], but `f` returns its own error type, so a handler can answer with any
    /// error from inside a transaction.
    pub async fn try_call<R, E, F>(&self, f: F) -> Result<R, E>
    where
        R: Send + 'static,
        E: From<DbError> + Send + 'static,
        F: FnOnce(&mut Connection) -> Result<R, E> + Send + 'static,
    {
        let conn = Arc::clone(&self.0);
        tokio::task::spawn_blocking(move || {
            let mut conn = conn.lock().unwrap_or_else(PoisonError::into_inner);
            f(&mut conn)
        })
        .await
        .map_err(|e| DbError::Task(e.to_string()))?
    }

    /// Run `f` on the connection on this thread. For startup, before serving.
    pub fn call_now<R, E>(&self, f: impl FnOnce(&mut Connection) -> Result<R, E>) -> Result<R, E> {
        let mut conn = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        f(&mut conn)
    }
}

fn migrate(conn: &mut Connection) -> Result<(), DbError> {
    let tx = conn.transaction()?;
    let applied: u32 = tx.pragma_query_value(None, "user_version", |r| r.get(0))?;
    let known = u32::try_from(MIGRATIONS.len()).expect("fewer than 2^32 migrations");
    if applied > known {
        return Err(DbError::TooNew(applied));
    }
    if applied == known {
        return Ok(());
    }
    for (version, sql) in (1..=known).zip(MIGRATIONS).skip(applied as usize) {
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", version)?;
    }
    let broken = tx
        .prepare("PRAGMA foreign_key_check")?
        .query_map([], |_| Ok(()))?
        .count();
    if broken > 0 {
        return Err(DbError::BrokenReferences(broken));
    }
    tx.commit()?;
    Ok(())
}

/// Store a guest: a new player `id` and their session.
pub fn insert_guest(
    conn: &mut Connection,
    id: &PlayerId,
    token_hash: &TokenHash,
    now: i64,
) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO players (id, created_at) VALUES (?1, ?2)",
        params![id.0, now],
    )?;
    insert_session(&tx, token_hash, id, now)?;
    tx.commit()
}

fn insert_session(
    conn: &Connection,
    token_hash: &TokenHash,
    player: &PlayerId,
    now: i64,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO sessions (token_hash, player_id, created_at, last_seen_at)
         VALUES (?1, ?2, ?3, ?3)",
        params![token_hash, player.0, now],
    )?;
    Ok(())
}

pub fn delete_session(conn: &Connection, token_hash: &TokenHash) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM sessions WHERE token_hash = ?1", [token_hash])?;
    Ok(())
}

/// The player of the session with this token hash, recorded as seen at `now`. A session last
/// seen at `expired` or earlier has expired: it's `None`, like an unknown one.
pub fn touch_session(
    conn: &Connection,
    token_hash: &TokenHash,
    now: i64,
    expired: i64,
) -> rusqlite::Result<Option<PlayerId>> {
    conn.query_row(
        "UPDATE sessions SET last_seen_at = ?1 WHERE token_hash = ?2 AND last_seen_at > ?3
         RETURNING player_id",
        params![now, token_hash, expired],
        |r| r.get(0).map(PlayerId),
    )
    .optional()
}

/// The hash recorded for a scenario version, if it has been recorded.
pub fn recorded_hash(
    conn: &Connection,
    id: &ScenarioId,
    version: u32,
) -> rusqlite::Result<Option<ContentHash>> {
    conn.query_row(
        "SELECT content_hash FROM scenario_versions WHERE scenario_id = ?1 AND version = ?2",
        params![id.as_str(), version],
        |r| r.get(0).map(ContentHash),
    )
    .optional()
}

pub fn record_version(
    conn: &Connection,
    id: &ScenarioId,
    version: u32,
    hash: &ContentHash,
    now: i64,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO scenario_versions (scenario_id, version, content_hash, loaded_at)
         VALUES (?1, ?2, ?3, ?4)",
        params![id.as_str(), version, hash.0, now],
    )?;
    Ok(())
}

/// Every scenario version some game is pinned to.
pub fn pinned_versions(conn: &Connection) -> rusqlite::Result<Vec<(ScenarioId, u32)>> {
    conn.prepare("SELECT DISTINCT scenario_id, scenario_version FROM games")?
        .query_map([], |r| Ok((ScenarioId(r.get(0)?), r.get(1)?)))?
        .collect()
}

/// A game that belongs to the player who asked. Only the queries below that filter by player
/// make one (its fields are private), and every query on one game takes one, so no per-game
/// query can skip the ownership check (DESIGN.md §6.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnedGame {
    id: GameId,
    scenario_id: ScenarioId,
    scenario_version: u32,
}

impl OwnedGame {
    pub fn id(&self) -> &GameId {
        &self.id
    }

    pub fn scenario_id(&self) -> &ScenarioId {
        &self.scenario_id
    }

    /// The scenario version the game is pinned to.
    pub fn scenario_version(&self) -> u32 {
        self.scenario_version
    }
}

/// The one ownership filter: the games of player `:player`.
const OWNED: &str = "SELECT id, scenario_id, scenario_version FROM games WHERE player_id = :player";

fn owned_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<OwnedGame> {
    Ok(OwnedGame {
        id: GameId(r.get(0)?),
        scenario_id: ScenarioId(r.get(1)?),
        scenario_version: r.get(2)?,
    })
}

/// Every game of `player`.
pub fn owned_games(conn: &Connection, player: &PlayerId) -> rusqlite::Result<Vec<OwnedGame>> {
    conn.prepare(OWNED)?
        .query_map(named_params! { ":player": player.0 }, owned_row)?
        .collect()
}

/// `player`'s game `id`. Someone else's game is `None`, like a missing one.
pub fn owned_game(
    conn: &Connection,
    player: &PlayerId,
    id: &GameId,
) -> rusqlite::Result<Option<OwnedGame>> {
    conn.query_row(
        &format!("{OWNED} AND id = :id"),
        named_params! { ":player": player.0, ":id": id.0 },
        owned_row,
    )
    .optional()
}

/// Delete `game` with its actions and score (`ON DELETE CASCADE`).
pub fn delete_game(conn: &Connection, game: &OwnedGame) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM games WHERE id = ?1", [&game.id.0])?;
    Ok(())
}

/// `player`'s game on `scenario`, if they have one.
fn owned_game_on(
    conn: &Connection,
    player: &PlayerId,
    scenario: &ScenarioId,
) -> rusqlite::Result<Option<OwnedGame>> {
    conn.query_row(
        &format!("{OWNED} AND scenario_id = :scenario"),
        named_params! { ":player": player.0, ":scenario": scenario.as_str() },
        owned_row,
    )
    .optional()
}

/// The game's version: the sequence number of its last action, 0 with none. Reads only the
/// primary key.
pub fn version(conn: &Connection, game: &OwnedGame) -> rusqlite::Result<u32> {
    conn.query_row(
        "SELECT COALESCE(MAX(seq), 0) FROM actions WHERE game_id = ?1",
        [&game.id.0],
        |r| r.get(0),
    )
}

/// A game with its actions, as stored (API JSON), in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredGame {
    pub game: OwnedGame,
    pub actions: Vec<String>,
}

impl StoredGame {
    /// The game's version, as [`version`] reads it: its actions are numbered from 1.
    pub fn version(&self) -> u32 {
        u32::try_from(self.actions.len()).unwrap_or(u32::MAX)
    }
}

/// Read `game`'s actions.
pub fn with_actions(conn: &Connection, game: OwnedGame) -> rusqlite::Result<StoredGame> {
    let actions = conn
        .prepare_cached("SELECT action FROM actions WHERE game_id = ?1 ORDER BY seq")?
        .query_map([&game.id.0], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(StoredGame { game, actions })
}

/// A game to store: new, with no actions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewGame {
    pub id: GameId,
    pub player: PlayerId,
    pub scenario_id: ScenarioId,
    pub version: u32,
    /// Whether it counts towards the ranking.
    pub counts: bool,
    pub now: i64,
}

/// What [`insert_game`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Inserted {
    Created,
    /// The player already has this game on the scenario; nothing was stored.
    Exists(GameId),
}

/// Store `game`, unless its player already has a game on its scenario. The UNIQUE constraint on
/// (player, scenario) decides.
pub fn insert_game(conn: &mut Connection, game: &NewGame) -> rusqlite::Result<Inserted> {
    let tx = conn.transaction()?;
    let created = tx
        .query_row(
            "INSERT INTO games (id, player_id, scenario_id, scenario_version, counts, created_at, last_action_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)
             ON CONFLICT (player_id, scenario_id) DO NOTHING RETURNING id",
            params![game.id.0, game.player.0, game.scenario_id.as_str(), game.version, game.counts, game.now],
            |_| Ok(()),
        )
        .optional()?;
    let inserted = match created {
        Some(()) => Inserted::Created,
        // The insert conflicted on (player, scenario), so that game exists.
        None => owned_game_on(&tx, &game.player, &game.scenario_id)?
            .map(|existing| Inserted::Exists(existing.id))
            .ok_or(rusqlite::Error::QueryReturnedNoRows)?,
    };
    tx.commit()?;
    Ok(inserted)
}

/// The `200` an action was answered with: the game's version after it, and the body as sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredResponse {
    pub seq: u32,
    pub body: String,
}

/// The response stored for idempotency key `key` on `game`, if the key has been seen.
pub fn stored_response(
    conn: &Connection,
    game: &OwnedGame,
    key: &str,
) -> rusqlite::Result<Option<StoredResponse>> {
    conn.query_row(
        "SELECT seq, response FROM actions WHERE game_id = ?1 AND idempotency_key = ?2",
        params![game.id.0, key],
        |r| {
            Ok(StoredResponse {
                seq: r.get(0)?,
                body: r.get(1)?,
            })
        },
    )
    .optional()
}

/// An applied action to store: its key, its API JSON and the response it was answered with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewAction<'a> {
    pub key: &'a str,
    pub action: &'a str,
    pub response: &'a StoredResponse,
    pub now: i64,
}

/// Store `new` as `game`'s action number `new.response.seq`, and record the time of the game's
/// last action. The (game, seq) primary key refuses a second action on the same version.
pub fn insert_action(conn: &Connection, game: &OwnedGame, new: &NewAction) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO actions (game_id, seq, idempotency_key, action, response, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            game.id.0,
            new.response.seq,
            new.key,
            new.action,
            new.response.body,
            new.now
        ],
    )?;
    conn.execute(
        "UPDATE games SET last_action_at = ?1 WHERE id = ?2",
        params![new.now, game.id.0],
    )?;
    Ok(())
}

/// Record that `game`'s player finished the first day they played.
pub fn first_day_ended(conn: &Connection, game: &OwnedGame, now: i64) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE games SET first_day_ended_at = ?1 WHERE id = ?2 AND first_day_ended_at IS NULL",
        params![now, game.id.0],
    )?;
    Ok(())
}

/// How far a stored game got, as the metrics count it (Unix ms).
pub struct PlayedGame {
    pub player: PlayerId,
    pub scenario: ScenarioId,
    /// When its first day ended.
    pub started_at: Option<i64>,
    /// When it ended, unless the player gave up.
    pub finished_at: Option<i64>,
}

/// Every game. An ended one has its `scores` row, stored with the action that ended it.
pub fn played_games(conn: &Connection) -> rusqlite::Result<Vec<PlayedGame>> {
    conn.prepare(
        "SELECT g.player_id, g.scenario_id, g.first_day_ended_at,
                (SELECT g.last_action_at FROM scores
                 WHERE game_id = g.id AND NOT EXISTS (
                     SELECT 1 FROM actions WHERE game_id = g.id AND action ->> 'type' = 'give_up'))
         FROM games g",
    )?
    .query_map([], |r| {
        Ok(PlayedGame {
            player: PlayerId(r.get(0)?),
            scenario: ScenarioId::new(r.get::<_, String>(1)?),
            started_at: r.get(2)?,
            finished_at: r.get(3)?,
        })
    })?
    .collect()
}

/// Store an ended game's score. It's written once and never changes.
pub fn insert_score(conn: &Connection, game: &OwnedGame, score: &Score) -> rusqlite::Result<()> {
    let bracket = serde_json::to_string(&score.bracket.bracket).expect("a bracket serializes");
    conn.execute(
        "INSERT INTO scores (game_id, bracket, alerts_closed, total) VALUES (?1, ?2, ?3, ?4)",
        params![game.id.0, bracket, score.alerts_closed, score.total],
    )?;
    Ok(())
}

/// `game`'s total score, if it has ended.
pub fn total(conn: &Connection, game: &OwnedGame) -> rusqlite::Result<Option<u32>> {
    conn.query_row(
        "SELECT total FROM scores WHERE game_id = ?1",
        [&game.id.0],
        |r| r.get(0),
    )
    .optional()
}
