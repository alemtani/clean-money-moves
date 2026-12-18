-- Migration 3: scenario format 3 adds alerts. Until the senior analyst game ships, a scenario
-- format change wipes every game instead of reading the old format (DECISIONS.md, "Contract
-- (M0)"). Players keep their identity. Never edit a migration once it has shipped; add the next
-- one instead.

DELETE FROM actions;
DELETE FROM games;
