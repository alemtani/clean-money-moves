-- Migration 8: the ranked cases' scenario files are replaced, so their games start over. Scenario
-- 28, the guided practice, keeps its games, and players keep their identity. Never edit a
-- migration once it has shipped; add the next one instead.

DELETE FROM debriefs WHERE game_id IN (SELECT id FROM games WHERE scenario_id <> '28');
DELETE FROM actions WHERE game_id IN (SELECT id FROM games WHERE scenario_id <> '28');
DELETE FROM games WHERE scenario_id <> '28';
