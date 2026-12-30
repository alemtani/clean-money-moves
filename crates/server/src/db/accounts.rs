//! Accounts and sign-in (DESIGN.md §6.3): who a session belongs to, and what a sign-in does to
//! the guest who made it.

use rusqlite::{Connection, OptionalExtension, Transaction, params};

use super::insert_session;
use crate::access::TEST_PLAYER;
use crate::accounts::Alias;
use crate::auth::{PlayerId, TokenHash};
use crate::google::Identity;

/// A sign-in to store: who Google says it is, and what to make for them.
pub struct SignIn {
    pub identity: Identity,
    /// The session that asked, if there was one. It ends.
    pub from: Option<TokenHash>,
    pub token_hash: TokenHash,
    /// The player to make if there's no guest to turn into one.
    pub new_player: PlayerId,
    /// Aliases for a new account, in order of preference.
    pub aliases: Vec<Alias>,
    pub now: i64,
}

/// Store a sign-in, all or nothing. A Google account seen before gets its player back; a guest's
/// games join it on the cases it has no game on, and the guest goes with the rest. A new Google
/// account takes over the guest, games and all.
pub fn sign_in(conn: &mut Connection, sign_in: &SignIn) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    let guest = match &sign_in.from {
        Some(session) => end_for_guest(&tx, session)?,
        None => None,
    };
    let player = match returning(&tx, &sign_in.identity.sub)? {
        Some(player) => {
            if let Some(guest) = &guest {
                absorb(&tx, guest, &player)?;
            }
            player
        }
        None => new_account(&tx, sign_in, guest.as_ref())?,
    };
    insert_session(&tx, &sign_in.token_hash, &player, sign_in.now)?;
    tx.commit()
}

/// End `session`. Its player, if they're a guest: a signed-in player's games stay with their own
/// account. `None` too if another sign-in has ended the session meanwhile.
fn end_for_guest(tx: &Transaction, session: &TokenHash) -> rusqlite::Result<Option<PlayerId>> {
    let player = tx
        .query_row(
            "DELETE FROM sessions WHERE token_hash = ?1 RETURNING player_id",
            [session],
            |r| r.get(0).map(PlayerId),
        )
        .optional()?;
    match player {
        Some(player) if alias(tx, &player)?.is_none() => Ok(Some(player)),
        _ => Ok(None),
    }
}

/// The player of the Google account `google_sub`, if it has signed in before.
fn returning(tx: &Transaction, google_sub: &str) -> rusqlite::Result<Option<PlayerId>> {
    tx.query_row(
        "SELECT player_id FROM accounts WHERE google_sub = ?1",
        [google_sub],
        |r| r.get(0).map(PlayerId),
    )
    .optional()
}

/// Move `guest`'s games to `player`, except on cases `player` has a game on, and delete `guest`
/// with whatever is left.
fn absorb(tx: &Transaction, guest: &PlayerId, player: &PlayerId) -> rusqlite::Result<()> {
    tx.execute(
        "UPDATE games SET player_id = ?1 WHERE player_id = ?2
         AND scenario_id NOT IN (SELECT scenario_id FROM games WHERE player_id = ?1)",
        [&player.0, &guest.0],
    )?;
    tx.execute("DELETE FROM players WHERE id = ?1", [&guest.0])?;
    Ok(())
}

fn new_account(
    tx: &Transaction,
    sign_in: &SignIn,
    guest: Option<&PlayerId>,
) -> rusqlite::Result<PlayerId> {
    let player = match guest {
        Some(guest) => guest.clone(),
        None => {
            tx.execute(
                "INSERT INTO players (id, created_at) VALUES (?1, ?2)",
                params![sign_in.new_player.0, sign_in.now],
            )?;
            sign_in.new_player.clone()
        }
    };
    for alias in &sign_in.aliases {
        let inserted = tx.execute(
            "INSERT INTO accounts (player_id, google_sub, email, alias, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (alias) DO NOTHING",
            params![
                player.0,
                sign_in.identity.sub,
                sign_in.identity.email,
                alias.as_str(),
                sign_in.now
            ],
        )?;
        if inserted == 1 {
            return Ok(player);
        }
    }
    Err(rusqlite::Error::QueryReturnedNoRows)
}

/// `player`'s alias. `None` for a guest, who has no account.
pub fn alias(conn: &Connection, player: &PlayerId) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        "SELECT alias FROM accounts WHERE player_id = ?1",
        [&player.0],
        |r| r.get(0),
    )
    .optional()
}

/// `player`'s email. `None` for a guest, `Some(None)` for an account without a verified one.
pub fn email(conn: &Connection, player: &PlayerId) -> rusqlite::Result<Option<Option<String>>> {
    conn.query_row(
        "SELECT email FROM accounts WHERE player_id = ?1",
        [&player.0],
        |r| r.get(0),
    )
    .optional()
}

/// An account, as the metrics count it.
pub struct StoredAccount {
    pub player: PlayerId,
    pub email: Option<String>,
    pub created_at: i64,
}

pub fn all(conn: &Connection) -> rusqlite::Result<Vec<StoredAccount>> {
    conn.prepare("SELECT player_id, email, created_at FROM accounts")?
        .query_map([], |r| {
            Ok(StoredAccount {
                player: PlayerId(r.get(0)?),
                email: r.get(1)?,
                created_at: r.get(2)?,
            })
        })?
        .collect()
}

/// Store a test account (`access.rs`) with a session. Its alias is "test account" and the next
/// number: a player's alias can't have a space, so none has taken it.
pub fn insert_test_account(
    conn: &mut Connection,
    player: &PlayerId,
    token_hash: &TokenHash,
    now: i64,
) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO players (id, created_at) VALUES (?1, ?2)",
        params![player.0, now],
    )?;
    tx.execute(
        "INSERT INTO accounts (player_id, google_sub, email, alias, created_at)
         SELECT ?1, ?1, NULL, 'test account ' || COUNT(*), ?2 FROM players
         WHERE id LIKE ?3 || '%'",
        params![player.0, now, TEST_PLAYER],
    )?;
    insert_session(&tx, token_hash, player, now)?;
    tx.commit()
}

/// Delete every test account, with its sessions and games.
pub fn delete_test_accounts(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM players WHERE id LIKE ?1 || '%'", [TEST_PLAYER])?;
    Ok(())
}

/// What [`set_alias`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AliasSet {
    Done,
    /// Another account has it.
    Taken,
    /// A guest has no account to name.
    NoAccount,
}

/// Change `player`'s alias. The UNIQUE constraint decides whether it's taken.
pub fn set_alias(conn: &Connection, player: &PlayerId, to: &Alias) -> rusqlite::Result<AliasSet> {
    let changed = conn.execute(
        "UPDATE accounts SET alias = ?1 WHERE player_id = ?2",
        [to.as_str(), &player.0],
    );
    match changed {
        Ok(0) => Ok(AliasSet::NoAccount),
        Ok(_) => Ok(AliasSet::Done),
        Err(e) if e.sqlite_error_code() == Some(rusqlite::ErrorCode::ConstraintViolation) => {
            Ok(AliasSet::Taken)
        }
        Err(e) => Err(e),
    }
}
