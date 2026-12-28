-- Migration 9: sessions (DESIGN.md §6.3, §6.6). A token now belongs to a session, not to a
-- player, so one player can be signed in on several devices. Each player's token becomes their
-- first session, so nobody loses a game.
-- Never edit a migration once it has shipped; add the next one instead.
--
-- `players` is rebuilt, because SQLite can't drop a UNIQUE column. Migrations run with foreign
-- keys off, so dropping the old table doesn't cascade to its games; they're checked at the end.
--
-- The primary key serves the token lookup on every request. `last_seen_at` has no index: each
-- authorized request rewrites it, and expiry is checked on the one row the token finds.

CREATE TABLE sessions (
    token_hash    BLOB PRIMARY KEY,           -- SHA-256 of the session's token, never the token
    player_id     TEXT NOT NULL REFERENCES players(id) ON DELETE CASCADE,
    created_at    INTEGER NOT NULL,           -- Unix milliseconds
    last_seen_at  INTEGER NOT NULL            -- the last authorized request; expiry counts from it
) STRICT;

INSERT INTO sessions (token_hash, player_id, created_at, last_seen_at)
    SELECT token_hash, id, created_at, last_seen_at FROM players;

CREATE TABLE new_players (
    id            TEXT PRIMARY KEY,           -- UUID
    created_at    INTEGER NOT NULL            -- Unix milliseconds
) STRICT;

INSERT INTO new_players (id, created_at) SELECT id, created_at FROM players;
DROP TABLE players;
ALTER TABLE new_players RENAME TO players;
