-- Migration 7: the debrief's grading (DESIGN.md §6.6, §6.7), one row per ended game. The score
-- is written once, with every credit, and never changes.
-- Never edit a migration once it has shipped; add the next one instead.
--
-- `credits` is what Jev answered (each graded decision's credit and the dated snapshot that gave
-- it); `score` is what the game made of it (each client's points, the rule and the total), frozen
-- so a later change to the scoring code never changes a stored score. `total` is a plain integer
-- so scores can be sorted and indexed later.
--
-- Indexes: a game's row is found by its primary key. The sweeper's look for failed rounds, every
-- half minute, reads debriefs_failed: a partial index holding only the failed rows, so it stays
-- small and is written only when a round fails or is retried.

CREATE TABLE debriefs (
    game_id     TEXT PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
    status      TEXT NOT NULL CHECK (status IN ('not_needed', 'pending', 'ready', 'failed')),
    credits     TEXT,                       -- JSON: each graded decision's credit and snapshot
    score       TEXT,                       -- JSON: the Score, once every credit is in
    total       INTEGER,                    -- the Score's total, stored with it
    error       TEXT,                       -- why the last round failed, for the server's log
    attempts    INTEGER NOT NULL DEFAULT 0, -- rounds started; sets the wait before a retry
    updated_at  INTEGER NOT NULL            -- Unix milliseconds: the status's last change
) STRICT;

CREATE INDEX debriefs_failed ON debriefs (status) WHERE status = 'failed';
