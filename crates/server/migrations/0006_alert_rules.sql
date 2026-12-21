-- Migration 6: scenario format 6 adds rulebook 2's alert rules, and the loader drops format 5.
-- Until the senior analyst game ships, a scenario format change wipes every game instead of
-- reading the old format (DECISIONS.md, "Contract (M0)"). Players keep their identity. Never edit
-- a migration once it has shipped; add the next one instead.

DELETE FROM actions;
DELETE FROM games;
