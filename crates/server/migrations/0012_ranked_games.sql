-- Migration 12: whether a game counts towards the ranking (DESIGN.md §6.3, §6.6). Decided when the
-- game starts and never changed, so a game a tester starts stays out of the ranking even after they
-- leave the tester list. No earlier game counts: any player could discard one and play again.
-- Never edit a migration once it has shipped; add the next one instead.

ALTER TABLE games ADD COLUMN counts INTEGER NOT NULL DEFAULT 0 CHECK (counts IN (0, 1));
