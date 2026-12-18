-- Migration 2: the switch to the senior analyst game (five clients, opening on day 2) wipes
-- every game instead of reading the six-client ones (DECISIONS.md, "Contract (M0)"). Players
-- keep their identity. Never edit a migration once it has shipped; add the next one instead.

DELETE FROM actions;
DELETE FROM games;
