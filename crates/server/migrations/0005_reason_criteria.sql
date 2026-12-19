-- Migration 5: scenario format 5 adds each client's reason criteria, and the loader drops format
-- 4. Until the senior analyst game ships, a scenario format change wipes every game instead of
-- reading the old format (DECISIONS.md, "Contract (M0)"). Players keep their identity. Never edit
-- a migration once it has shipped; add the next one instead.

DELETE FROM actions;
DELETE FROM games;
