-- Migration 3: a day's decisions become one batch (`end_day` with its decisions), replacing
-- `file_sar`. Until the senior analyst game ships, a change to stored actions or the scenario
-- format wipes every game instead of reading the old ones (DECISIONS.md, "Contract (M0)").
-- Players keep their identity. Never edit a migration once it has shipped; add the next one.

DELETE FROM actions;
DELETE FROM games;
