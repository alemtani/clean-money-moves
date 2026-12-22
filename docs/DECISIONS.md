# Decisions and defaults

Rulings that refine `docs/PRD.md`. Where an entry is more specific than the PRD, this file wins. Entries are ruled in review unless marked **Default** (assumed, not yet reviewed). Each entry says what was decided and why. What the code and tests already say is not repeated here: read the owning crate, its tests and `fixtures/scenarios/fixture/EXPECTED.md`. Alternatives that were viable but not chosen are in `docs/ALTERNATIVES.md`, under the same headings: read it only before reopening a ruling.

## Visibility and display

- The feed shows only transactions with at least one side in one of the 5 clients' accounts; other accounts, at our bank or not, are external. Visibility is a general "viewer can see this transaction" rule, not hardcoded to one bank, so it carries over to Phase 2.
- The dashboard has no gaps: every game day gets a point, and a day with no activity is zero.

## Clients

- **Default.** A client is an entity from `HI-Small_accounts.csv` and may hold several accounts at the bank (pattern 183's launderer does). No pattern routes through two accounts of one entity, so separate entities are never merged into one client.

## Profiles and decoys

- No client's KYC card, read alone before the game, may look more suspicious than another. The card's expected activity is the baseline the player compares against: a mismatch between card and activity is a clue, and an innocent client's alerts are explained by their card or history (the foreign-currency decoy is an importer).
- The KYC card is individual or business, category, number of accounts and expected activity (PRD §3.7). No legal form (all three v1 launderers are sole proprietorships, a signal across replays) and no account open date (HI-Small has none; a made-up date looks like a real risk factor and means nothing).
- The card's expected activity is money in and money out per day in the home currency, the payment formats, and one line each for the usual counterparties and the source of funds. Real KYC files state monthly figures; daily ones match the game's timeline, and Help says this is a simplification.
- The launderer's cover is an ordinary small domestic business that fits its non-laundering activity, so the laundering shows as a change against its own baseline.
- Names are parodies of well-known names from the bank's country ("Barkleys" for Barclays), for every client, launderer included, so the style singles no one out. The launderer's name is never the funniest or most pointed of the set. Client and bank names use no real place; briefings and card descriptions may.
- Every client card has one "Word on the street" line: a rumour of about the same weight for every client, launderer included, describing reputation, not the transactions. Lesson: rumours and risk factors aren't evidence; a change in the transactions is. A decoy's rumour may be half true (the payment it hints at is real, what it implies is wrong; the debrief shows the innocent reading). The launderer's rumour may echo its laundering only after the pattern has already given it away, never before its first laundering payment out.
- Player-facing text uses plain words for trade and finance terms and keeps slogans, slang and cultural references, if each line is short and reads fine without the reference. No tap-to-explain glosses in v1.
- **Default.** No client gets a sector AML guidance treats as high risk (car dealers, precious metals, casinos, money transfer, real estate, art, crypto), nor a themed one that is (bookies, bingo halls, arcades, charity shops, bureaux de change, launderettes). No client or counterparty name uses shell-company words ("Holdings", "Capital", "Global", "Trading", "Consulting"), and no counterparty name carries a legal-form suffix ("LLC", "Inc", "GmbH", "Ltd"). Checked in the content review.
- Banks get names fitting their country, accounts get numbers in their country's style, so a game can't be looked up in the public dataset. Bank-name lists (parodies topped up with invented names) are content in the admin repository; account-number styles are code, as facts about a country. Our bank's name comes from the content; every other bank's comes from a seeded shuffle blind to what its accounts do.
- Timestamps go through one monotone time-of-day warp per scenario: same day, same order, same regularity, different times (DESIGN.md §5.3).
- Each scenario has at least 2 hard decoys, each targeting a recorded misconception (PRD §4.2). No decoy is built to imitate the one-off-counterparty signal. A naturally busy innocent client with many new counterparties is one decoy type, not required (v1 uses it in 211 and 28); its lesson is to look for counterparties that pay once and never return, arriving over several days, with money that moves on. Decoys first picked for near-$10k cash stay, as "cash-heavy means suspicious" decoys.
- Scenario 28 has a British theme (cast in the admin repository's draft). At most two food and drink clients per set. Both cash-heavy decoys (A and B) stay; swap one if playtests show the case is too obvious. The football club decoy stays: football isn't on the high-risk list, and the UK's 2025 risk assessment calling clubs an emerging risk makes it better bait.

## Time

- **Default.** One game day is one calendar day of dataset timestamps; weekends count.
- Scenarios use dataset days 1–10 at most: days 11–18 are a sparse tail where most transactions are laundering. So every cash-out day satisfies 3 ≤ *k* ≤ 10.
- No real calendar dates. The UI shows "Day *d* · weekday" and the time of day, never the total number of days ("Day 5", never "Day 5 of 7", which would reveal *k*). The weekday lets players tell weekday businesses from seven-day ones.

## Amounts and currency

- Raw amounts, unscaled, even when a client moves billions.
- "Foreign currency" means not the client's usual currency, which in practice is the bank's home currency.

## Currency

- **Default.** USD equivalents use a fixed rate table built from the dataset's own cross-currency transactions, checked against 2022 rates, frozen into each scenario file.
- USD is the one reading currency, for a newcomer rather than for an analyst's realism: every amount not in USD shows its USD equivalent, and the home currency, named once in the case header, decides only the "FX" tag on amounts not in it.

## Typologies

- v1 uses fan-in, fan-out and gather-scatter. Scatter-gather is excluded: from one bank it looks like plain fan-in or fan-out. Cycle, stack, bipartite and random appear only in the info tab and debrief explanations.

## Cash (no CTR)

- No CTR mechanic and no cash or structuring alert (PRD §3.8, §9). AMLworld models no reporting threshold or structuring, and its laundering hops are all ACH, so a CTR badge would be noise and a cash alert would only ever fire on innocent clients. Cash stays visible as a payment format, and "most cash" stays a baseline.

## SAR and cash-out timing

- *k* is the only timing number. The game plays days 1 to *k* − 1 and, if the launderer is still free, ends on the morning of day *k*: "the money's gone". Day *k*'s cash-out appears only in the debrief. Outcomes: caught, closed the launderer, out of SARs, money gone, gave up.
- The game opens at the end of day 2, and the first decisions come then: every counterparty is new on day 1, and day 2 is the first day regulars can be told from new ones. The baselines start at day 2 too.
- A SAR is filed at the end of a day and its result arrives the next morning. A correct SAR on day *k* − 1 wins (it lands before the cash-out during day *k*; in 28 the near miss is shown on the verdict screen). A wrong SAR on day *k* − 1 loses, even with a SAR left: no extra day, no same-night retry.

## Player tools and display

- Tools, and noisy leads. The player gets an analyst's tools for organizing visible data: per-client counterparty graph with a day window, grouping, a first-appearance marker, money-in and money-out charts, filters. Alerts come from fixed rules and are noisy by design, so they lead without answering; no risk scores or other ranking of clients. All are built only from transactions already shown.
- Alert rules are fixed across scenarios, so a scenario that alerts its launderer too plainly is fixed in its data, never by tuning a rule for it.
- Grouping, not truncation; nothing is dropped. A client's day shows one row per counterparty (repeats collapsed with count and total), overflow collapses into an expandable "+N more" row, and the raw feed with every column is always available. **Default:** 5 rows per client per day before "+N more" (set in playtests).
- Highlighting marks a counterparty's first appearance and mutes counterparties not active today. No strict day-over-day diff: weekday-only payments would flash as new and gone. Day 1 gets no special treatment.
- On a phone the counterparty graph drops its edge labels and cuts long names; tapping a box or an edge shows its details in a card under the graph (desktop has the labels and the card too).
- Transfers between one client's own accounts aren't drawn in its counterparty graph; the table shows them.
- The grouped table marks NEW on a row whose day is that counterparty's first day for the client, in any day section; muting stays the graph's, relative to the window's day. A day's rows run in order of their first payment, so "+N more" folds the latest rows, not the smallest.
- The debrief's flow graph puts accounts in columns by hop distance from the launderer and steps through the hops in time order ("◀ Step / Step ▶", from all hops down to one and back). A seen hop takes its currency and format from the launderer's transaction with the same ends, day and minute, rather than a transaction ID on `FlowEdge`. If there's no such transaction, the label shows the server's USD amount only.
- **Default.** Each client's chart shows daily money in and out (USD, all formats) plus "net flow" since day 1, never "balance": the data has no opening balances and AMLworld doesn't conserve amounts. No per-account balance (replaces PRD §3.7's "current balance").
- The day window ("Through day N", view only) moves the graph, chart and table together, and day N is "today" for their markers. It's component state, not in the URL like the open tab: End day and a reopen land on today, so a past day is never taken for the current one. It stays put across tabs, to compare clients on one day.
- The money chart's scale is per client, so a large client doesn't flatten the others. It keeps a fixed width per day and scrolls sideways rather than squeezing.
- **Default.** The pass-through lesson doesn't claim money leaves "in similar amounts", which doesn't hold in AMLworld. Teach timing and one-off counterparties.

## Scenario picks

- v1: fan-in 183 (Germany Bank #18), fan-out 211 (Japan Bank #8), gather-scatter 28 (UK Bank #29). 28 was chosen over 15 (only 2 inflows before paying out, *k* = 5). 211's set uses `800A60A40` in place of `800A5D9E0`, so no baseline picks its launderer. Every scenario must pass all five baselines (A5) on every SAR day. Drafts are in the admin repository.
- 28 goes first: reviewed, frozen and built end to end before 183 and 211 are reviewed.
- A scenario doesn't ship every dataset transaction. The extractor thins each client's background activity to what a player can read in one day's graph and table, keeping its shape (regular counterparties, formats, rhythm), and keeps every laundering transaction. Lint and the baselines run on what ships. The amount kept is set per scenario at freeze and tuned in playtests. "Nothing is dropped" above is about the display, not extraction.

## Game flow (design step 3)

- **Default.** Players pick a case from a list (no random draw); the list never reveals a typology. One game per scenario per player, kept until 180 days of inactivity; starting a case you have a game for returns it. A game is pinned to the scenario ID and version it started on.
- No restart or retry in v1: after a wrong SAR or a finished game you know too much. A dev-only reset is the testing kill switch. Give up is available at any point and ends the game as a loss.
- The story briefing names a fictional syndicate and, like profiles, carries no signal about any client.
- Every transaction shows a payment reference and external counterparties show names, as a real bank sees (replaces the PRD's "no memos"). References are short, unverified (no quantities, prices or invoice values), all in one style, and the launderer's are plausible for its front. Reviewed before freeze for wording that singles out the launderer (DESIGN.md §5.1).
- All player-facing text is authored data in the admin repository: names, profiles, bank-name lists, every counterparty name and transaction reference, case text, debrief, walkthrough, verdict lines. Nothing is generated at load or play time, and the extractor holds no word lists or templates. Names and references are keyed by dataset account and row, so they survive re-extraction. A `stub` command lists every counterparty and transaction still missing text, so authoring starts from the real list.
- Content gets a plain first version during implementation and improves after playtests; each update is a new scenario version. **Default:** verdict lines are written per scenario in the bank's country's flavour (British for 28, German for 183, Japanese for 211) with an English gloss where needed; the rest of the UI is English.
- The debrief's authored text: a day-by-day walkthrough (the debrief's money timeline) of what happened and why, tied to a principle of the typology, and of how an analyst would have triaged the alerts and decided each client on those days (PRD §3.9); decoy explanations of at most two sentences; typology text shown on request; and the launderer's `why`, the case's story, kept apart from what the bank saw. Every number is hand-checked against the data, cites only days 1 to *k* − 1 (except the cash-out), never quotes a time of day (the warp changes times), and is written literally.
- "End-of-game feedback" means the debrief; no analytics. The deterministic debrief, the bracket included, shows at once with no model call; a game with no decision never calls a model. At game end Jev grades the reasons, then the LLM writes the feedback, which takes the credits as context (DESIGN.md §6.7). A failed stage leaves the rest of the debrief standing and never scores a reason in its place. The score favours consistency over availability: grading runs on demand when the debrief is opened, a failure says the points aren't ready yet, with no retry button, and the next opening a minute or more later grades again; the score is stored once every credit is in and never changes. Failed feedback shows as unavailable with a retry (at most 3 per game). The feedback model is Claude Opus 5.5 (`claude-opus-5-5`) with structured output, grounded in scenario facts, and each entry must quote the reason it answers verbatim. Results are stored on the game, so refresh and resume never call a model again; no cross-game cache.

## Senior analyst game (design)

- Closed and cleared clients leave the day view's tabs for one resolved list: name, the day and the reason given. It has no closed or cleared label, since both mean the client is done. The morning banner needs the name, and they still appear as counterparties of open clients.
- EDD stands for real EDD's closer monitoring, not its requests to the client: every client was escalated, so the analyst already sees all their activity, and waiting another day is what remains. Help sets it in the context of CDD and says so.
- A day's decisions are one `end_day` action holding a list of (client, decision, reason); a client left out stays on EDD. A list, not an object keyed by client, because a JSON object silently keeps the last of two equal keys; a duplicate client is rejected.
- The counterparty graph's default is one setting for the whole game, never per client (a client drawn differently would point at itself) or per scenario: collapsed to alerted counterparties only if the shipped alerts show every v1 launderer's pattern by day *k* − 1, otherwise every counterparty. It's measured by running this repository's alert rules on the shipped scenarios locally, never committed, and the rulebook is never tuned toward that coverage.
- Jev is called from Rust over HTTP through OpenRouter's Decisions API, pinned to a dated snapshot recorded with every result, so no Python runs outside `spike/`. The game's reason criteria and the admin repository's Jev checks may send private scenario content to TypeSafe's API through OpenRouter: a leak there spoils a case, nothing more.
- Rapid movement of funds looks back over days *d* − 1 and *d* at the end of each day *d*: money in over the window, and money out only after the window's first money in (pass-through: money arrives, then leaves). It fires when money in is at least $10,000 and that money out at least 80% of it, in USD, with moves between the client's own accounts counted as neither. Like a real alert, it lists every transaction those totals count: the window's money in, and its money out after the first money in. Outflows aren't matched to the money that funded them; real rules compare totals. A breach on the day after an alert's last update adds the transactions it doesn't hold yet; any other breach opens a new one, and a breach that adds no transaction isn't an update. There's no per-payment floor: like real rules, only the window's total has a minimum.
- The other seven rules (rulebook 2) work like rapid movement: measured at the end of each day the client moved money, in USD, with own-account moves counted as neither, and an alert holds every transaction its totals count. Funnel in (out): at least 5 distinct senders (recipients) over days *d* − 2 to *d*, at least 3 of them new; a counterparty is new when its first payment with the client, either way, falls inside the window and after day 1, which is history. Activity above expected profile: a day's money in over 150% of the card's daily money in, and the same for money out; the alert holds the day's payments the way that went over. Change from previous activity: a day's money in plus money out at least 3× its daily average over every day before it, quiet days included, and at least $10,000, from day 2. Foreign activity: the same, over payments with a currency other than the case's home currency on either side; a first foreign day measures against an average of 0. Same or similar amounts: one way at a time, at least 3 payments over 3 days whose highest is within 5% of the lowest, together at least $10,000; the alert holds the largest such group (most payments, then the larger total). Round amounts: at least 3 payments over 3 days in exact multiples of 1,000 of the currency the client's account sees them in (received for money in, paid for money out).
- Every client has an alert by the opening day, so none starts the game alert-free, which would set it apart. Lint refuses a scenario that misses it, and it's fixed in the scenario's data, never the rules. Rulebook 1's single rule can't promise it, so it applies from rulebook 2.
- Equal suspicion makes one Jev call in the game's client order, not an average over orders, and gates at a confidence of 0.25, which with five clients is a top share of 0.4, and at a top-two share of 0.6 (PRD §6): the cards alone mustn't point a player most of the way to the launderer, whom the data should find, and two front-runners give the case away as surely as one. Its KYC cards include their expected daily amounts, without the currency: they're authored, unlike the transaction amounts the check leaves out.
- Reason grading sends each sample for its client's right decision only (a close for an innocent client, a SAR for the launderer), since those are the only decisions the game grades. The sample reasons sit in the scenario file beside the criteria they test, so the two are frozen together in one version; the server loads them and never uses or sends them.

## Out of scope (possible extensions)

- A SAR propagating to other banks that deal with the client, which would make the non-hub typologies playable.
- Per-country cash rules (US CTR, Germany's proof of origin for cash over €10,000, Japan's ID checks) and structuring as a typology, or a scenario-specific threshold shown only where a client's cash clearly structures.
- A player feedback form; it returns as case ratings in a case library (DESIGN.md §9).

## Architecture (design step 3)

- The north star is an app-store mobile app, so the server speaks JSON and releases each day: an app bundle is as inspectable as a browser. Stack: Rust for everything authoritative with an axum JSON API and SQLite; a React + Vite app, later wrapped with Capacitor (PRD §5).
- The browser only displays; Rust decides. Rust computes visibility, first appearances, daily totals and the state machine; the browser does slider filtering, grouping and layout. Game rules belong in `crates/game`, never in handlers or SQL.
- One job, one place, at the earliest stage that has its inputs: extraction, lint, load, then the request. Each fact, check or guarantee has a single owner and others rely on it. Work that depends only on the scenario never runs per request.
- Every response carries the whole visible view, no deltas, compressed. 28's largest view is about 15 KB compressed, and `ETag` with `304` avoids resending an unchanged one.
- Every action needs `If-Match` (game version) and an `Idempotency-Key`; the key names the intent, so a seen key returns its stored response whatever the retry's `If-Match` or body. Anonymous bearer tokens, never in the URL; someone else's game is `404`. No rate limits in v1: a spend limit on the LLM key caps cost.
- A reason over 500 characters is `400` at the request, not a game rule in `apply`: a lower cap later must never stop a stored game from replaying. A missing or blank reason on a close or SAR is a game rule (`422`).
- **Default.** The counterparty graph is plain SVG with its own layered layout, no graph library.
- SQLite through `rusqlite`, one connection behind a mutex, on `spawn_blocking`. A shipped migration is never edited: a schema change is a new migration.
- This repository is public. Scenario files, extractor configs, seeds and drafts live in the private admin repository and reach the server at deploy; the public repo has a hand-written fixture. Git history and the public dataset can still give answers away; accepted, since a cheater only spoils their own game (DESIGN.md §6.9).
- HI-Small is CDLA-Sharing-1.0: the game credits IBM's AMLworld and links the licence on an About screen and in the README.

## Implementation plan (step 4)

- Milestones: M0 contract → M1 core flow end to end on the fixture (tracks A data, B Rust core, C web, D deploy) → M2 → M3 → step 5. The core flow includes tokens, ownership, storage with resume by replay, `If-Match`, idempotency and the dev reset, since every endpoint depends on them.
  - **M2, features** (parallel): the theme; visualizations (graph, money in/out and net flow, day slider, grouping, first-appearance and muted markers); the deterministic debrief (reveal, highlighted laundering, typology and flow graph, walkthrough, decoys, SAR timeline); LLM feedback (background call, polling, retry, grounding check; `debriefs` is migration 2); the give-up button with its `gave_up` E2E test, and the full case list; primer, info tab and About screen.
  - **M3, content and freeze:** rich content for 28, reviewed, then frozen (its profiles are agreed; its debrief text, walkthrough, F's cash cover story and E's cheque direction are settled before freeze); then 183 and 211: review, content, lint and baselines, freeze.
  - **Step 5:** feedback eval, the Jev checks, phone playtests.
- **Name.** The product is Clean Money Moves everywhere a player or reader sees it, repository names included (GitHub redirects the old ones). The browser storage keys (`ftml.*`) and the Fly app keep the old name: renaming the token's key would drop every existing player's identity, and a new app name means a new Fly app.
- **Theme.** Dark only: a trading desk lettered like a console (JetBrains Mono throughout, capitals for headings, buttons and labels, one teal accent, red for a wrong SAR and the confirm of something that can't be undone). Fonts are bundled with the app (`@fontsource`), not fetched from a font service.
- The debrief sends only what its screen shows: the launderer's transactions and their counterparties, and every client's verdict with its explanation (PRD §3.9). The server makes these choices; the web app renders them.
- The debrief endpoint serves `DebriefView`'s deterministic part. Its `feedback` status and the `ETag` arrive with the LLM feedback (migration 2): a status before then would be a placeholder that looks real.
- Without dev mode, `DELETE /api/v1/games/{id}` is the router's `404`, not `405`: a `405` with `Allow` would reveal production routes.
- **A3.** The disguise's generator (`chacha20`, `rand`) is pinned exactly: bumping either re-disguises every scenario, so it's a deliberate change with a new scenario version.
- **A4b.** Hidden hops run on days 1 to *k* only: the debrief graph ends at the cash-out, since later hops between other banks are nothing the player could have seen. The case's home currency comes from the player's bank's country, in the country table in code.
- **A4c.** The build runs lint and writes nothing with a problem, and never overwrites an existing version: a written file would hold its version number. Admin CI lint stays the gate before deploy.
- **A5.** The six baselines: highest volume, most cash, most unique counterparties, most foreign currency, most one-off counterparties, most alerts (PRD §6). Ties are a hit; a top score of 0 picks nobody. Most alerts is reported but doesn't fail a scenario: every client has an alert by the opening day, so it ties everyone there, and a launderer with more alerts is what real alerting is for. Counts follow the spike's definitions (a client's transactions are those on its tab; one-off means a (counterparty, amount) pair seen once), so its results carry over number for number. No "most one-off references" baseline: references are reviewed by eye.
- **A6.** A scenario's `v<n>.json` is committed to the admin repository only when its content is complete; 28's baselines must match the spike's.
- **Track C** (the browser displays, never decides; every rule it shows comes from the view):
  - The app keeps its screen in the URL hash, so a refresh returns to the same screen; the open client tab is React state, kept across End day.
  - The day view has five client tabs and no combined tab (PRD §3.7's feed is the five together). A tab holds the client's card and every transaction touching its accounts. The card lists no accounts: those belong in the raw feed's columns.
  - Each open client's card holds its decision for the day: EDD (the default), Close or SAR, the last two with a reason box. Unfinished decisions are kept in browser storage per game and day, and cleared when the day ends. A closed or cleared client leaves the tabs for the resolved list (name, day, reason); the morning banner sits above the tabs.
  - An ended game shows its verdict screen in place of the day view. The debrief has its own route.
  - Give up, after its confirm, also lands on the verdict screen, not straight on the debrief (DESIGN.md §3, functional 5): the scenario's gave-up verdict line is shown like every other ending's.
  - The transaction table shows the latest day first, each day in time order.
  - Amounts use `Intl.NumberFormat("en-GB")` in their own currency; formatting only.
  - The reason box is capped at 500 with a counter; Close and SAR can't be set without a reason.
  - The app retries an action only when no response came back, with the same key. A `5xx` is shown, and a `401` forgets the token.
  - The dev reset has a "Discard game" button on the case list, which learns dev mode from the list's `dev_mode`.
  - The briefing and help are pop-ups (native `<dialog>`) over the screen, not screens of their own. Which one is open is kept in the history entry, not the hash, so Back closes it, a refresh keeps it open, and the screen under it keeps its route. A new game opens with the briefing over day 2. How to play is open in the briefing until the first one is closed on that device, and folded after.
  - Help (getting started, strategy, learn more, acknowledgments) is static text in the app, the same for every case, so it needs no game and gives away none. It isn't scenario content, so it isn't authored in the admin repository. Its red flags are the PRD's general signs, and its traps are general misconceptions, never one case's decoy.
- **Track D:**
  - The server runs on Fly.io: one always-on machine with a volume for SQLite, a Docker image deployed from CI, and axum serving the built app from the same origin (no CORS until Capacitor). The host must not stand in the way of offline multiplayer later. An ordinary container moves hosts in an afternoon and holds WebSockets.
  - `crates/game` stays runnable on a phone with no server: no clock, disk, network or environment, and randomness only from a seed (CI's wasm32 build and `crates/game/clippy.toml`).
  - Scenario files go into the image at deploy from the admin repository's `main`. Only `scenarios/*/v*.json` are shipped, never configs, seeds or content. No build cache is exported, since a pull request's workflow can restore a public repository's cache. The deploy runs only from `main`, after CI.
  - The deployed app runs in dev mode while the game is in testing, so the owner can replay cases on a phone. Turn it off before the game opens to players. The risk is small: the reset deletes only the caller's own game.
  - **Backups:** Fly volume snapshots, daily and kept 14 days, plus one before each deploy so a migration can be rolled back. SQLite runs in WAL mode. The database holds no personal data, so a backup kept with the host is enough for now.

## Verification (step 4 on)

- Every change ends as a pull request filled in from `.github/pull_request_template.md`. Claude never merges.
- Red-green-refactor for `crates/*`. Each new test is first seen failing for the intended reason; the PR shows the red and green runs. Refactor is a required step in its own commit(s), with tests unchanged and green, recorded in the PR. Mutants and coverage run on the final code; they measure the tests, not the design.
- No tautological tests. Expected values are worked out by hand from the fixture, never from the code under test. Go through the public API; never mock the unit under test; no unread snapshots. Invariants are `proptest` property tests.
- A PR is a vertical slice: the least change, backend and frontend together, that can be fully validated end to end (unit, integration, leak test, E2E and screenshots, as each applies). There is no line budget. The slice decides its size; the diff touches nothing the slice doesn't need, which doesn't mean packing code into fewer lines. Existing code in a slice's way is reshaped first in its own PR with no behaviour change and tests unchanged. Tests are DAMP: each reads on its own, repeated setup included, and has no size budget. Before starting, a planned split is raised with the user, with its order and why. One concern per PR, green on its own and revertible, leaving no placeholder for a later PR to undo. Prefer an established crate to hand-rolled code. Build nothing ahead for a later PR.
- The user approves the design before code: game flow and state machine, requirements, components and how they interact, and the contract with who owns what. The implementation is Claude's. A design question found mid-work goes to the user before the PR, never into the PR or an issue.
- A PR is approved on its What / Why / How against the approved design and on its Verification, not by reading its code; frontend changes on their screenshots. The PR states its contract change, or none. CI, the leak test and lint, not reading, guard hidden information and the disguise.
- CI enforces the rest (`.github/workflows/ci.yml`; its checks are required on `main`, which has branch protection: PR required, no force pushes or deletion, admins included): fmt, clippy `-D warnings` with 80-line functions, tests, `ts-rs` freshness, wasm32 core build, coverage floors that only go up (`coverage-floors.json`; `crates/game` ≥ 90), `cargo-mutants --in-diff` with no missed mutants, web typecheck, Vitest and Playwright. An `allow` or `#[mutants::skip]` needs a comment saying why.
- Test layers: unit; integration over real HTTP with a temporary SQLite and the fixture; the leak test, which plays every outcome and scans every response before the debrief for hidden information; Playwright E2E at phone viewport, at least one per reachable outcome.
- A frontend change carries phone and desktop screenshots from the passing Playwright run, pushed to the orphan `pr-evidence` branch (one folder per working branch) and embedded in the PR. There's no pixel-diff regression while the UI is changing.
- A PR is finished when it opens: no follow-up issues for its own scope. Frontend changes are also checked by running the app locally on a real scenario from the admin repository (never committed or screenshotted into this repository), and E2E checks that a table's cells lie inside its visible box, not only that they exist. A gap that can't be closed in the session, or a new problem a fix turns up, goes to the user before the PR opens or merges.
- Exempt from TDD: `spike/`, docs-only changes, and authored content (checked by review and lint).
- An issue closes only once its change is live. PRs say `Part of #<n>`, never a closing keyword. After the merge's deploy succeeds, phone and desktop screenshots of the deployed app showing the change go to the reviewer, and the issue is closed with a comment naming the deployed commit. Those screenshots show real scenarios, so they never go into this public repository: not in issues, PRs or `pr-evidence`.

## Contract (M0)

- One JSON file per scenario version (`<id>/v<n>.json`). Everything hidden sits in the scenario's `answer` part, never on transactions or clients, so code building a view can't reach it by accident. The file holds days 1 to *k* only, with no calendar dates.
- The loader parses and sorts by (day, minute, ID), and releasing day *d* is a prefix of that list. Every other check (IDs, days, the cash-out, a USD rate for every currency used, content) is `scenario::lint`, which runs as admin CI over every scenario file, using the tools from this repository's `main` (the server deploys from `main`), on each PR, push and daily. The server doesn't re-check scenario files.
- The loader reads every format version ever shipped, upgrading old ones. A deployed version is never edited; a change is a new version, and startup refuses a changed hash.
- Amounts are `f64`, summed in (day, minute, ID) order and compared through `money::approx_eq`. The rate table is approximate anyway.
- The server holds scenarios in memory behind `ScenarioStore`. It can later load on demand behind the same interface.
- A transaction with both sides in one client's accounts is shown, but counts as neither money in nor out, and its counterparty isn't new.
- API types are generated from Rust with `ts-rs`, never written by hand. Stored actions use the API's JSON, so `Action` changes must keep reading old games. One exception: until the senior analyst game ships, a change to stored actions or the scenario format wipes the games with a new migration (players kept) and the loader drops the formats before it, since nobody plays it seriously yet. A format change ships expand-then-contract, so no deploy goes red: a public PR's loader and lint read formats N and N + 1 (an old file reads with defaults) and deploys on the admin repository's old files; an admin PR adds the new version and removes the old ones; then a public PR drops format N and wipes the games, and its deploy is the first without them. Lint computes every rulebook those formats can hold.
- Grouping happens in the browser, so the "no transaction dropped" test is a Vitest test.
- The fixture is hand-written and lives here: it's test data for the code that defines a valid scenario, not an answer key. It passes lint in every CI run, and its expected values are worked out in its `EXPECTED.md`. If it's ever deployed, it goes through the admin repository like any scenario.
