# Decisions and defaults

Rulings that refine `docs/PRD.md`. Where an entry is more specific than the PRD, this file wins. Entries are ruled in review unless marked **Default** (assumed, not yet reviewed). Each entry says what was decided and why. What the code and tests already say is not repeated here: read the owning crate, its tests and `fixtures/scenarios/fixture/EXPECTED.md`. Alternatives that were viable but not chosen are in `docs/ALTERNATIVES.md`, under the same headings: read it only before reopening a ruling.

## Visibility and display

- The feed shows only transactions with at least one side in one of the case's clients' accounts; other accounts, at our bank or not, are external. Visibility is a general "viewer can see this transaction" rule, not hardcoded to one bank, so it carries over to Phase 2.

## Clients

- **Default.** A client is an entity from `HI-Small_accounts.csv` and may hold several accounts at the bank. No pattern routes through two accounts of one entity, so separate entities are never merged into one client.

## Profiles and decoys

- No client's KYC card, read alone before the game, may look more suspicious than another. The card's expected activity is the baseline the player compares against: a mismatch between card and activity is a clue, and an innocent client's alerts are explained by their card or history (the foreign-currency decoy is an importer).
- The KYC card is individual or business, category, number of accounts and expected activity (PRD §3.7). No legal form (all three v1 launderers are sole proprietorships, a signal across replays) and no account open date (HI-Small has none; a made-up date looks like a real risk factor and means nothing).
- The card's expected activity is money in and money out per day in the home currency, the payment formats, and one line each for the usual counterparties and the source of funds. Real KYC files state monthly figures; daily ones match the game's timeline, and the bubble on the expected amounts says so. The screen shows only the amounts and the counterparties, always, since those are what a player checks payments against; a fold hid them.
- The launderer's cover is an ordinary small domestic business that fits its non-laundering activity, so the laundering shows as a change against its own baseline.
- Names are parodies of well-known names from the bank's country ("Barkleys" for Barclays), for every client, launderer included, so the style singles no one out. The launderer's name is never the funniest or most pointed of the set. Client and bank names use no real place; briefings and card descriptions may.
- The card has no rumour about the client: the alerts are the suspicion, and gossip is one more thing to read. An older case file may still hold one, unseen, since live files are never edited.
- Player-facing text uses plain words for trade and finance terms and keeps slogans, slang and cultural references, if each line is short and reads fine without the reference. No tap-to-explain glosses in v1.
- **Default.** No client gets a sector AML guidance treats as high risk (car dealers, precious metals, casinos, money transfer, real estate, art, crypto), nor a themed one that is (bookies, bingo halls, arcades, charity shops, bureaux de change, launderettes). No client or counterparty name uses shell-company words ("Holdings", "Capital", "Global", "Trading", "Consulting"), and no counterparty name carries a legal-form suffix ("LLC", "Inc", "GmbH", "Ltd"). Checked in the content review.
- Banks get names fitting their country, accounts get numbers in their country's style, so a game can't be looked up in the public dataset. Bank-name lists (parodies topped up with invented names) are content in the admin repository; account-number styles are code, as facts about a country. Our bank's name comes from the content; every other bank's comes from a seeded shuffle blind to what its accounts do.
- Timestamps go through one monotone time-of-day warp per scenario: same day, same order, same regularity, different times (DESIGN.md §5.3).
- Each scenario has at least 2 hard decoys, each targeting a recorded misconception (PRD §4.2). No decoy is built to imitate the one-off-counterparty signal. A naturally busy innocent client with many new counterparties is one decoy type, not required; its lesson is to look for counterparties that pay once and never return, arriving over several days, with money that moves on. Decoys first picked for near-$10k cash stay, as "cash-heavy means suspicious" decoys.
- Scenario 28 has a British theme (cast in the admin repository's draft). At most two food and drink clients per set. Both cash-heavy decoys (A and B) stay; swap one if playtests show the case is too obvious. The football club decoy stays: football isn't on the high-risk list, and the UK's 2025 risk assessment calling clubs an emerging risk makes it better bait.

## Time

- **Default.** One game day is one calendar day of dataset timestamps; weekends count.
- Scenarios use dataset days 1–10 at most: days 11–18 are a sparse tail where most transactions are laundering. So every cash-out day satisfies 3 ≤ *k* ≤ 10.
- No real calendar dates. The UI shows "Day *d* · weekday" and the time of day, never the total number of days ("Day 5", never "Day 5 of 7", which would reveal *k*). The weekday lets players tell weekday businesses from seven-day ones.

## Amounts and currency

- Raw amounts, unscaled, even when a client moves billions.
- "Foreign currency" means not the client's usual currency, which in practice is the bank's home currency.

## Currency

- **Default.** Conversions use a fixed rate table built from the dataset's own cross-currency transactions, checked against 2022 rates, frozen into each scenario file.
- The bank's home currency, named in the case header, is the one reading currency, because the KYC card is written in it and an analyst compares against the card. The server sends every alert amount, daily total and row total in it. A payment keeps the currency it was made in; one in foreign currency is tagged "FX" and shows its home-currency equivalent. The foreign activity alert names its currencies. Alert rules still measure in USD, so they're the same at every bank, and their USD thresholds are shown converted and rounded.

## Typologies

- A case's typology is one a single bank can see whole: fan-in, fan-out or gather-scatter. Scatter-gather is excluded: from one bank it looks like plain fan-in or fan-out. Cycle, stack, bipartite and random appear only in debrief explanations.

## Cash (no CTR)

- No CTR mechanic and no cash or structuring alert (PRD §3.8, §9). AMLworld models no reporting threshold or structuring, and its laundering hops are all ACH, so a CTR badge would be noise and a cash alert would only ever fire on innocent clients. Cash stays visible as a payment format, and "most cash" stays a baseline.

## Report and cash-out timing

- *k* is the only timing number. The game plays days 1 to *k* − 1 and, if the launderer is still free, ends on the morning of day *k*: "the money's gone". Day *k*'s cash-out appears only in the debrief. Outcomes: caught, closed the launderer, out of reports, money gone, gave up.
- The game starts on day 1, whenever the laundering starts. The false alarms before it are the game: the player has to stay ready without knowing whether the launderer has come up yet.
- A decision's result shows at once. A report takes effect when it's made, so a right one on day *k* − 1 lands before the cash-out during day *k*, and the verdict screen shows the near miss. A second report waits for the next day even so: two in one day is guessing.

## Player tools and display

- Tools, and noisy leads. The player gets an analyst's tools for organizing visible data: per-client counterparty graph with a day window, grouping, a first-appearance marker, filters. Alerts come from fixed rules and are noisy by design, so they lead without answering; no risk scores or other ranking of clients. All are built only from transactions already shown.
- Alert rules are fixed across scenarios, so a scenario that alerts its launderer too plainly is fixed in its data, never by tuning a rule for it.
- Grouping, not truncation; nothing is dropped. A client has one row per counterparty across all days, not one per day, so a regular reads differently from a stranger who pays once. Those with no payment on the day shown are folded, overflow folds behind "N more", and the table of every payment is always available. **Default:** 8 rows before "N more" (set in playtests).
- Highlighting marks a counterparty's first appearance and mutes counterparties not active today. No strict day-over-day diff: weekday-only payments would flash as new and gone. Day 1 gets no special treatment.
- Red marks only what the alerts opened or updated on the day shown single out (PRD §3.8), in the counterparty list, the graph and the table alike. The server lists those payments on each alert update, so a look back at an earlier day shows that day's; the browser never works out what a rule means. A payment in an alert that isn't singled out stays plain, and the alert itself lists it.
- An alert opens into its counterparties, not its payments, because its line counts them ("24 recipients in 2 days, 8 of them first-timers, all today") and the player checks that count. They're ordered by money rather than by time, so the payment that matters isn't lost among small ones. Only the payments its last measurement counted are listed, so the list always adds up to the line; a look back shows the earlier ones.
- On a phone the counterparty graph drops its edge labels and cuts long names; tapping a box or an edge shows its details in a card under the graph (desktop has the labels and the card too).
- Transfers between one client's own accounts aren't drawn in its counterparty graph; the table shows them.
- The counterparty list marks NEW on the counterparty's first day for the client, relative to the day shown, so stepping back through the days shows who was new on each. Muting stays the graph's.
- The debrief's flow graph puts accounts in columns by hop distance from the launderer and steps through the hops in time order ("◀ Step / Step ▶", from all hops down to one and back). A seen hop takes its currency and format from the launderer's transaction with the same ends, day and minute, rather than a transaction ID on `FlowEdge`. If there's no such transaction, the label shows the server's home-currency amount only.
- No money-in/money-out chart: the day's totals head the counterparty list and the expected amounts are on the KYC card, so a chart of them adds reading without an answer. No balance either: the data has no opening balances and AMLworld doesn't conserve amounts.
- The day window (a button per day, view only) sits above the client's page and moves everything on it together: alerts, counterparty list, graph and table. The day shown is "today" for their markers. It's component state, not in the URL: the next client and a reopen land on today, so a past day is never taken for the current one, and an earlier day says the game hasn't moved.
- **Default.** The pass-through lesson doesn't claim money leaves "in similar amounts", which doesn't hold in AMLworld. Teach timing and one-off counterparties.

## Scenario picks

- v1 has three cases. Scenario 28 (UK Bank #29) is gather-scatter, chosen over 15 (only 2 inflows before paying out, *k* = 5). The picks for the others, with their reasons, are in the admin repository. Every scenario must pass all five baselines (A5) on every day a report can catch the launderer, from day 2.
- 28 goes first: reviewed, frozen and built end to end before the other two are reviewed.
- A scenario doesn't ship every dataset transaction. The extractor thins each client's background activity to what a player can read in one day's graph and table, keeping its shape (regular counterparties, formats, rhythm), and keeps every laundering transaction. Lint and the baselines run on what ships. The amount kept is set per scenario at freeze and tuned in playtests. "Nothing is dropped" above is about the display, not extraction.

## Game flow (design step 3)

- **Default.** Players pick a case from a list (no random draw); the list never reveals a typology. One game per scenario per player, kept until 180 days of inactivity; starting a case you have a game for returns it. A game is pinned to the scenario ID and version it started on.
- A ranked case has no restart or retry: after a finished game you know too much. Only testers can start one over, and their games never count towards a ranking (DESIGN.md §6.3). Practice can be started over by anyone, since everyone takes the same path. Give up is available at any point and ends the game as a loss.
- The story briefing names a fictional syndicate and, like profiles, carries no signal about any client.
- Every transaction shows a payment reference and external counterparties show names, as a real bank sees (replaces the PRD's "no memos"). References are short, unverified (no quantities, prices or invoice values), all in one style, and the launderer's are plausible for its front. Reviewed before freeze for wording that singles out the launderer (DESIGN.md §5.1).
- All player-facing text is authored data in the admin repository: names, profiles, bank-name lists, every counterparty name and transaction reference, case text, debrief, walkthrough. Nothing is generated at load or play time, and the extractor holds no word lists or templates. Names and references are keyed by dataset account and row, so they survive re-extraction. A `stub` command lists every counterparty and transaction still missing text, so authoring starts from the real list.
- Content gets a plain first version during implementation and improves after playtests; each update is a new scenario version. The whole UI is in plain English: how a game ended reads the same in every case, with no local sayings (DESIGN.md §2.2). The backend chooses the words, of the endings and a decision's result alike, and the app only renders them, so a new ending needs no frontend change.
- The debrief's authored text: the trail, one text per day up to the cash-out, about the launderer only, saying what set that day's alert off and what it meant (PRD §3.9); `report_from_day`, the first day with enough evidence to report it, chosen by the author, with the launderer's right reason as the strong reason, so that answer rests only on what was visible by that day; each other client's right reason; typology text shown on request; and the launderer's `why`, the case's story, kept apart from what the bank saw. Every number is hand-checked against the data, cites only days 1 to *k* − 1 (except the cash-out), never quotes a time of day (the warp changes times), and is written literally.
- The debrief is being redesigned on its own (PRD §3.9). It holds up nothing else: until then it drops only what rests on a written reason, and keeps each client's right reason, which explains the client rather than the player's answer. It lists only the clients the player decided on, or it would tell how many there were.

## Senior analyst game (design)

- **One client at a time.** The part that wasn't fun was switching between five clients, each with several alerts. So a day is a queue, and the player decides on one client before seeing the next. The screen says how many are waiting, which is the pressure, and not who.
- **Closing settles alerts, not clients:** "I've seen this, stop telling me", as with an on-call alarm. Updates stay quiet and a new alert brings the client back, however often. New names in an alert already running are an update (PRD §3.8), so a busy client doesn't return every day.
- **No process of elimination.** The number of clients varies by case and is never told, and nobody is ever cleared for good.
- **The clock is per day, not per client.** Attention is what's limited, and clearing false alarms fast is what buys time for the one that matters. Running out costs a day, never the game. The player's device keeps it and is trusted (DESIGN.md §6.1): only the device knows what was decided in time, and a server that cut a day off would take decisions away from someone on a slow connection.
- **A day is sent once, when it's over,** and its results come then. The next client shows without waiting for the network, and a report doesn't tell the player anything about the clients still in the queue.
- **Points are alerts closed,** like tickets. The brackets by report and day stay above them, or letting the launderer run would earn more than catching them.
- **No written reasons and no grading.** Explainability matters in AML, but here a reason moved the score little next to the decisions themselves, and the stakes are better kept low.
- **Few rules on cases, added only when playing shows a need.** The three in PRD §4.2 only keep the launderer in play. There's no limit on how often a client returns, how short an alert is, or how many clients come up in a day. An unwanted alert is removed by leaving out its background payments.
- EDD stands for real EDD's closer monitoring, not its requests to the client: waiting another day is what remains. The player sees it as **Keep watching**.
- The counterparty graph's default is one setting for the whole game, never per client (a client drawn differently would point at itself) or per scenario: collapsed to alerted counterparties only if the shipped alerts show every v1 launderer's pattern by day *k* − 1, otherwise every counterparty. It's measured by running this repository's alert rules on the shipped scenarios locally, never committed, and the rulebook is never tuned toward that coverage.
- Jev is called from Rust over HTTP through OpenRouter's Decisions API, pinned to a dated snapshot recorded with every result, so no Python runs outside `spike/`. The admin repository's Jev check may send private scenario content to TypeSafe's API through OpenRouter: a leak there spoils a case, nothing more.
- Rapid movement of funds looks back over days *d* − 1 and *d* at the end of each day *d*: money in over the window, and money out only after the window's first money in (pass-through: money arrives, then leaves). It fires when money in is at least $10,000 and that money out at least 80% of it, in USD, with moves between the client's own accounts counted as neither. Like a real alert, it lists every transaction those totals count: the window's money in, and its money out after the first money in. Outflows aren't matched to the money that funded them; real rules compare totals. Every day is measured, quiet ones included. An alert stays open while its rule breaches day after day, and is updated with the transactions it doesn't hold yet on each of those days that has one of its own. A breach after a day without one opens a new alert, but only if a transaction of that day is in it: the same payments never open a second one. There's no per-payment floor: like real rules, only the window's total has a minimum.
- The other seven rules (rulebook 2) work like rapid movement: measured at the end of each day, in USD, with own-account moves counted as neither, and an alert holds every transaction its totals count. Funnel in (out): at least 5 distinct senders (recipients) over days *d* − 2 to *d*, at least 3 of them new; a counterparty is new when its first payment with the client, either way, falls inside the window and after day 1, which is history. Activity above expected profile: a day's money in over 150% of the card's daily money in, and the same for money out; the alert holds the day's payments the way that went over. Change from previous activity: a day's money in plus money out at least 3× its daily average over every day before it, quiet days included, and at least $10,000, from day 2. Foreign activity: the same, over payments with a currency other than the case's home currency on either side; a first foreign day measures against an average of 0. Same or similar amounts: one way at a time, at least 3 payments over 3 days whose highest is within 5% of the lowest, together at least $10,000; the alert holds the largest such group (most payments, then the larger total). Round amounts: at least 3 payments over 3 days in exact multiples of 1,000 of the currency the client's account sees them in (received for money in, paid for money out).
- Equal suspicion makes one Jev call in the game's client order, not an average over orders, and gates at a confidence of 0.25, which with five clients is a top share of 0.4 (it's measured above an even split, so it holds for any number), and at a top-two share of 0.6 (PRD §6): the cards alone mustn't point a player most of the way to the launderer, whom the data should find, and two front-runners give the case away as surely as one. Its KYC cards include their expected daily amounts, without the currency: they're authored, unlike the transaction amounts the check leaves out.

## Guided practice

- Everyone takes one fixed path and types nothing (DESIGN.md §6.10): a first case teaches how to read an alert, and a free choice would need hints for every way it can go wrong. The server enforces the path, not only the browser.
- Practice plays the way the game asks: it closes innocent clients the day they come up. It has no clock.

## Out of scope (possible extensions)

- A SAR propagating to other banks that deal with the client, which would make the non-hub typologies playable.
- Per-country cash rules (US CTR, Germany's proof of origin for cash over €10,000, Japan's ID checks) and structuring as a typology, or a scenario-specific threshold shown only where a client's cash clearly structures.
- A player feedback form; it returns as case ratings in a case library (DESIGN.md §9).

## Architecture (design step 3)

- The north star is an app-store mobile app, so the server speaks JSON and releases each day: an app bundle is as inspectable as a browser. Stack: Rust for everything authoritative with an axum JSON API and SQLite; a React + Vite app, later wrapped with Capacitor (PRD §5).
- The browser only displays; Rust decides. Rust computes visibility, first appearances, daily totals and the state machine; the browser does slider filtering, grouping and layout. Game rules belong in `crates/game`, never in handlers or SQL.
- One job, one place, at the earliest stage that has its inputs: extraction, lint, load, then the request. Each fact, check or guarantee has a single owner and others rely on it. Work that depends only on the scenario never runs per request.
- Every response carries the whole visible view, no deltas, compressed. 28's largest view is about 15 KB compressed, and `ETag` with `304` avoids resending an unchanged one.
- Every action needs `If-Match` (game version) and an `Idempotency-Key`; the key names the intent, so a seen key returns its stored response whatever the retry's `If-Match` or body. Bearer session tokens, never in the URL; someone else's game is `404`. No rate limits in v1: no request costs more than the machine it runs on.
- **Default.** The counterparty graph is plain SVG with its own layered layout, no graph library.
- SQLite through `rusqlite`, one connection behind a mutex, on `spawn_blocking`. A shipped migration is never edited: a schema change is a new migration.
- This repository is public. Scenario files, extractor configs, seeds and drafts live in the private admin repository and reach the server at deploy; the public repo has a hand-written fixture. The public dataset can still give answers away; accepted, since a cheater only spoils their own game (DESIGN.md §6.9).
- Nothing public gives a ranked case away: docs, commits, PRs, issues and screenshots never name its pattern, cash-out day or clients. Scenario 28 is guided practice, so it may be shown. Public evidence uses the fixture or 28; anything from a ranked case goes to the user privately.
- HI-Small is CDLA-Sharing-1.0: the game credits IBM's AMLworld and links the licence in Help's credits and in the README.

## Implementation plan (step 4)

- Milestones: M0 contract → M1 core flow end to end on the fixture (tracks A data, B Rust core, C web, D deploy) → M2 → M3 → step 5. The core flow includes tokens, ownership, storage with resume by replay, `If-Match`, idempotency and starting over, since every endpoint depends on them.
  - **M2, features** (parallel): the theme; visualizations (graph, day slider, grouping, first-appearance and muted markers); the debrief (reveal, highlighted laundering, typology and flow graph, trail, the other clients); the give-up button with its `gave_up` E2E test, and the full case list; primer, info tab and About screen.
  - **M3, content and freeze:** rich content for 28, reviewed, then frozen (its profiles are agreed; its debrief text, walkthrough, F's cash cover story and E's cheque direction are settled before freeze); then the other two: review, content, lint and baselines, freeze.
  - **Step 5:** the Jev checks, phone playtests.
- **Name.** The product is Clean Money Moves everywhere a player or reader sees it, repository names included (GitHub redirects the old ones). The browser storage keys (`ftml.*`) and the Fly app keep the old name: renaming the token's key would drop every existing player's identity, and a new app name means a new Fly app.
- **Theme.** Dark only: a trading desk lettered like a console (JetBrains Mono throughout, capitals for headings, buttons and labels, one teal accent, red for a wrong report and the confirm of something that can't be undone). Fonts are bundled with the app (`@fontsource`), not fetched from a font service.
- The debrief sends only what its screen shows: the launderer's transactions and their counterparties, and every client's verdict with its explanation (PRD §3.9). The server makes these choices; the web app renders them.
- **A3.** The disguise's generator (`chacha20`, `rand`) is pinned exactly: bumping either re-disguises every scenario, so it's a deliberate change with a new scenario version.
- **A4b.** Hidden hops run on days 1 to *k* only: the debrief graph ends at the cash-out, since later hops between other banks are nothing the player could have seen. The case's home currency comes from the player's bank's country, in the country table in code.
- **A4c.** The build runs lint and writes nothing with a problem, and never overwrites an existing version: a written file would hold its version number. Admin CI lint stays the gate before deploy.
- **A5.** The six baselines: highest volume, most cash, most unique counterparties, most foreign currency, most one-off counterparties, most alerts (PRD §6). Ties are a hit; a top score of 0 picks nobody. Most alerts is reported but doesn't fail a scenario: a launderer with more alerts is what real alerting is for. Counts follow the spike's definitions (a client's transactions are those on its tab; one-off means a (counterparty, amount) pair seen once), so its results carry over number for number. No "most one-off references" baseline: references are reviewed by eye.
- **A6.** A scenario's `v<n>.json` is committed to the admin repository only when its content is complete; 28's baselines must match the spike's.
- **Track C** (the browser displays, never decides; every rule it shows comes from the view):
  - The app keeps its screen in the URL hash, so a refresh returns to the same screen.
  - The day view shows the client in front of the player: the card and every transaction touching their accounts. The card lists no accounts: those belong in the columns of the table of every payment.
  - The three decisions stay at the bottom of the screen: Close, Keep watching (EDD) and Report (a SAR). Each brings in the next client at once; the day's results show above the next day.
  - An ended game shows its verdict screen in place of the day view. The debrief has its own route.
  - Give up, after its confirm, also lands on the verdict screen, not straight on the debrief (DESIGN.md §3, functional 5): it says so like every other ending.
  - The transaction table shows the latest day first, each day in time order.
  - Amounts use `Intl.NumberFormat("en-GB")` in their own currency; formatting only.
  - The app retries an action only when no response came back, with the same key. A `5xx` is shown, and a `401` forgets the token, which leaves the player a guest, so they land in a new practice game that says why.
  - A guest gets no home page: the app opens guided practice itself, since it's the only case they can play, and signing in stays in the top bar.
  - The Google client ID is built into the page, since Google shows it to every player anyway. The server's copy is a deploy setting; both come from one GitHub variable. A deploy with neither the ID nor the secret has no sign-in, and one with only one of them stops before it reaches the running app.
  - The browser keeps a sign-in's one-time secret itself, in the tab, so the server stores nothing until the sign-in succeeds.
  - The briefing, help and account window are pop-ups (native `<dialog>`) over the screen, not screens of their own. Which one is open is kept in the history entry, not the hash, so Back closes it, a refresh keeps it open, and the screen under it keeps its route. A new game opens with the briefing over its opening day.
  - Help and word bubbles are static text in the app, the same for every case, so they need no game and give away none. They aren't scenario content, so they aren't authored in the admin repository. Nothing about them is kept in browser storage, which goes stale; hints belong to guided practice only.
- **Track D:**
  - The server runs on Fly.io: one always-on machine with a volume for SQLite, a Docker image deployed from CI, and axum serving the built app from the same origin (no CORS until Capacitor). The host must not stand in the way of offline multiplayer later. An ordinary container moves hosts in an afternoon and holds WebSockets.
  - `crates/game` stays runnable on a phone with no server: no clock, disk, network or environment, and randomness only from a seed (CI's wasm32 build and `crates/game/clippy.toml`).
  - Scenario files go into the image at deploy from the admin repository's `main`. Only `scenarios/*/v*.json` are shipped, never configs, seeds or content. No build cache is exported, since a pull request's workflow can restore a public repository's cache. The deploy runs only from `main`, after CI.
  - The deploy stops unless the tester list and the test token are set, so a missing setting can't leave the live app without a way to check ranked cases.
  - **Metrics:** totals only, on a port the internet can't reach, shown in Fly's Grafana (DESIGN.md §6.11). Completions are the main sign that players are having a good time. Players are counted from saved games and accounts, so nothing new is stored about them, and there's no cookie, tracker or outside analytics service.
  - **Backups:** Fly volume snapshots, daily and kept 14 days, plus one before each deploy so a migration can be rolled back. SQLite runs in WAL mode. The only personal data is a signed-in player's Google ID and email, so backups stay with the host and are gone after 14 days.

## Verification (step 4 on)

- Every change ends as a pull request filled in from `.github/pull_request_template.md`. Claude never merges.
- Red-green-refactor for `crates/*`. Each new test is first seen failing for the intended reason; the PR shows the red and green runs. Refactor is a required step in its own commit(s), with tests unchanged and green, recorded in the PR. Mutants and coverage run on the final code; they measure the tests, not the design. So before opening a PR, Claude reads the whole diff as a reviewer: tests can't fail on code that gives the right result for the wrong stated reason, such as one branch for two rules that share a result.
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
- The loader parses and sorts by (day, minute, ID), and releasing day *d* is a prefix of that list. Every other check (IDs, days, the cash-out, a USD rate for the home currency and every currency used, content) is `scenario::lint`, which runs as admin CI over each scenario's newest version, using the tools from this repository's `main` (the server deploys from `main`), on each PR, push and daily. The server doesn't re-check scenario files.
- **Players finish the version they started.** A live scenario file is never edited or deleted: a change is a new version beside it, new games start on the newest, and an ended game keeps its file too, since its debrief is built from it. Startup refuses a changed hash or a missing version a game is pinned to, and admin CI refuses the pull request first. **A change to the game flow or rules is the exception:** the code runs one flow, so the games on the old one are cleared by a migration, their players start again on the new version, and the old files and formats go with them. A wrong answer key can be cleared the same way. The user approves each clearing, since finished games and their scores go too. The aim is to settle the rules before players have ranked scores.
- The loader reads every format a live file uses. A new optional field keeps the format number. It goes up only when a field is removed or changes meaning, and then the loader converts older files to the new shape. Such a change ships in two steps, so no deploy goes red: a public PR's loader reads the new format too, then an admin PR adds the new version. Older versions only have to load (`scenario-lint --load-only`): a check added since can't apply to a file that can't be edited. Formats 1 to 6 are refused: their files were withdrawn and their games wiped before this rule.
- A version pins the case, not the server's code. So a new feature is off for a scenario file that doesn't have it, and a setting goes in the scenario file only when two live cases need to differ. `fixtures/saved-games/` holds stored games that every PR opens and plays on: a failure means the change breaks old games, so it's either fixed or, for an approved change of flow, the games are cleared and the folder replaced.
- Amounts are `f64`, summed in (day, minute, ID) order and compared through `money::approx_eq`. The rate table is approximate anyway.
- The server holds scenarios in memory behind `ScenarioStore`. It can later load on demand behind the same interface.
- A transaction with both sides in one client's accounts is shown, but counts as neither money in nor out, and its counterparty isn't new.
- API types are generated from Rust with `ts-rs`, never written by hand. Stored actions use the API's JSON, so `Action` changes must keep reading old games.
- Grouping happens in the browser, so the "no transaction dropped" test is a Vitest test.
- The fixture is hand-written and lives here: it's test data for the code that defines a valid scenario, not an answer key. It passes lint in every CI run, and its expected values are worked out in its `EXPECTED.md`. If it's ever deployed, it goes through the admin repository like any scenario.
