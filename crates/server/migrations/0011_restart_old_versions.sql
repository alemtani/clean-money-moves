-- Migration 11: scenario format 6 is dropped, and the case files written in it are withdrawn. Each
-- case already has a newer version in format 7, so only the games on a replaced version start over.
-- The other games stay, and players keep their identity and account. Never edit a migration once it
-- has shipped; add the next one instead.

CREATE TEMP TABLE replaced AS
    SELECT g.id FROM games g
    WHERE g.scenario_version < (
        SELECT MAX(v.version) FROM scenario_versions v WHERE v.scenario_id = g.scenario_id
    );

DELETE FROM debriefs WHERE game_id IN (SELECT id FROM replaced);
DELETE FROM actions WHERE game_id IN (SELECT id FROM replaced);
DELETE FROM games WHERE id IN (SELECT id FROM replaced);
DROP TABLE replaced;
