-- Migration 10: accounts (DESIGN.md §6.3, §6.6). A player with an account is signed in with
-- Google; a player without one is a guest.
-- Never edit a migration once it has shipped; add the next one instead.
--
-- Indexes: an account is read by its player (the primary key) and, at sign-in, by its Google
-- account (UNIQUE). UNIQUE on the alias is what makes aliases unique; NOCASE ignores the capitals
-- of ASCII letters, the only letters an alias can hold. sessions_player serves the sign-in that
-- deletes a guest player, whose sessions cascade.

CREATE TABLE accounts (
    player_id   TEXT PRIMARY KEY REFERENCES players(id) ON DELETE CASCADE,
    google_sub  TEXT NOT NULL UNIQUE,               -- Google's permanent account ID
    email       TEXT,                               -- as of the first sign-in; NULL if unverified
    alias       TEXT NOT NULL UNIQUE COLLATE NOCASE, -- the only name other players may see
    created_at  INTEGER NOT NULL                    -- Unix milliseconds
) STRICT;

CREATE INDEX sessions_player ON sessions (player_id);
