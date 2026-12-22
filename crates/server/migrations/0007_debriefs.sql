-- Migration 7: the debrief's grading (DESIGN.md §6.6, §6.7), one row per ended game. The score
-- is written once, with every credit, and never changes.
-- Never edit a migration once it has shipped; add the next one instead.
--
-- `credits` is what Jev answered (each graded decision's credit and the dated snapshot that gave
-- it); `score` is what the game made of it (each client's points, the rule and the total), frozen
-- so a later change to the scoring code never changes a stored score. `total` is a plain integer
-- so scores can be sorted and indexed later.
--
-- Indexes: a game's row is found by its primary key. The sweeper's look for unfinished rounds,
-- every half minute, reads debriefs_unfinished: a partial index holding only the pending and
-- failed rows, so it stays small and a finished row leaves it.

CREATE TABLE debriefs (
    game_id     TEXT PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
    status      TEXT NOT NULL CHECK (status IN ('not_needed', 'pending', 'ready', 'failed')),
    credits     TEXT,                       -- JSON: each graded decision's credit and snapshot
    score       TEXT,                       -- JSON: the Score, once every credit is in
    total       INTEGER,                    -- the Score's total, stored with it
    error       TEXT,                       -- why the last round failed, for the server's log
    attempts    INTEGER NOT NULL DEFAULT 0, -- rounds started: the latest round's number
    updated_at  INTEGER NOT NULL            -- Unix ms: the status's last change (a round's start)
) STRICT;

CREATE INDEX debriefs_unfinished ON debriefs (status) WHERE status IN ('pending', 'failed');
