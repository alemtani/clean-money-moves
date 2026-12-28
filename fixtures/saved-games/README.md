# Saved games

Games as the server stored them, each on the case file it was started on. `crates/server/tests/saved_games.rs` opens every one and plays on with those still in play, so a change that would break or alter a player's saved game fails here instead of in the live app (DECISIONS.md, "Contract (M0)").

One folder per case-file format:

- `scenario.json`: a frozen copy of the fixture in that format.
- `games.json`: each game's stored actions, and how it stands after them: `status`, `day` (the last day shown) and, once ended, `outcome`. Worked out by hand from the fixture's `EXPECTED.md`.

**Don't edit a folder to make a failing test pass.** A failure means the change breaks saved games, so make it read them. The one exception is an approved change of game flow, which clears players' games: its pull request replaces the folder too. A new format, or a new shape of stored action, that keeps old games adds a folder.
