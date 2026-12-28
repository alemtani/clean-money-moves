# Saved games

Games as the server stored them, each on the case file it was started on. `crates/server/tests/saved_games.rs` opens every one, so a change that would break or alter a player's saved game fails here instead of in the live app (DECISIONS.md, "Contract (M0)").

One folder per case-file format:

- `scenario.json`: a frozen copy of the fixture in that format.
- `games.json`: each game's stored actions, and how it stands after them: `status`, `day` (the last day shown) and, once ended, `outcome`. Worked out by hand from the fixture's `EXPECTED.md`.

**Never edit or delete a folder here,** as with a live case file. If a test fails, the change breaks saved games: make it read them. A new format, or a new shape of stored action, adds a folder.
