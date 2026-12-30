//! What a player may do (DESIGN.md §6.3): a guest plays practice, a signed-in player the ranked
//! cases too, and a tester can also start a ranked case over. The server decides on every
//! request; the app draws what it's told.

use std::collections::HashSet;

use rusqlite::Connection;

use uuid::Uuid;

use crate::auth::PlayerId;
use crate::db::accounts;

/// How a test account's player ID starts. Every other player's is a UUID, so none can look like one.
pub const TEST_PLAYER: &str = "test-account";

pub fn test_player(id: Uuid) -> PlayerId {
    PlayerId(format!("{TEST_PLAYER}-{id}"))
}

/// `TESTER_EMAILS`: the accounts, by email address, with a tester's powers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Testers(HashSet<String>);

impl Testers {
    /// Addresses separated by commas, whatever their capitals.
    pub fn parse(list: &str) -> Testers {
        let addresses = list.split(',').map(|email| email.trim().to_lowercase());
        Testers(addresses.filter(|email| !email.is_empty()).collect())
    }

    fn include(&self, email: &str) -> bool {
        self.0.contains(&email.to_lowercase())
    }
}

/// Each level can do everything the one before it can.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Guest,
    SignedIn,
    Tester,
}

impl Access {
    /// `player`'s level now, so a tester taken off the list stops being one at the next request.
    pub fn of(conn: &Connection, testers: &Testers, player: &PlayerId) -> rusqlite::Result<Access> {
        Ok(match accounts::email(conn, player)? {
            None => Access::Guest,
            Some(email) => Access::of_account(testers, player, email.as_deref()),
        })
    }

    /// The level of a `player` with an account, by its email if that was verified.
    pub fn of_account(testers: &Testers, player: &PlayerId, email: Option<&str>) -> Access {
        match email {
            _ if player.0.starts_with(TEST_PLAYER) => Access::Tester,
            Some(email) if testers.include(email) => Access::Tester,
            _ => Access::SignedIn,
        }
    }

    /// Whether the player may play a case that is `practice`, or ranked if not.
    pub fn can_play(self, practice: bool) -> bool {
        practice || self != Access::Guest
    }

    /// Whether the player may delete their game on the case and start it again.
    pub fn can_start_over(self, practice: bool) -> bool {
        practice || self == Access::Tester
    }

    /// Whether a game the player starts on the case counts towards the ranking. A tester's never
    /// does: they can play again knowing the answer.
    pub fn counts(self, practice: bool) -> bool {
        !practice && self == Access::SignedIn
    }
}
