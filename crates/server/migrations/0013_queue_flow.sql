-- Migration 13: the queue flow (DESIGN.md §6.1). Games hold decisions of the flow it replaces, so
-- every game starts over, practice included; players keep their identity and account. Reasons are
-- no longer graded: a game's score is stored with the action that ends it. Never edit a migration
-- once it has shipped; add the next one instead.
--
-- `total` is a plain integer so scores can be sorted and indexed later. A game's score is found by
-- its primary key.

DROP TABLE debriefs;
DELETE FROM actions;
DELETE FROM games;

-- When the player finished the first day they played, for the metrics (DESIGN.md §6.11). NULL until
-- then.
ALTER TABLE games ADD COLUMN first_day_ended_at INTEGER;

CREATE TABLE scores (
    game_id        TEXT PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
    bracket        TEXT NOT NULL,      -- JSON: the Bracket the game ended in
    alerts_closed  INTEGER NOT NULL,
    total          INTEGER NOT NULL
) STRICT;
