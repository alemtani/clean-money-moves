# Alternatives not chosen

Viable options that were weighed against a ruling in `docs/DECISIONS.md` and not chosen, with their concrete pros and cons. Headings match DECISIONS.md. Read this before reopening a ruling, not for routine work. Design-level alternatives are in DESIGN.md §8.

## Profiles and decoys

- **Account open dates → a seeded random date (2009–2021) for every client account.** Pros: a fuller, more bank-like card. Cons: decoration that looks like evidence. A variant that kept the launderer from holding the newest or oldest account is a signal, and with this repository public a player could rule out two of the six.

## Game flow (design step 3)

- **Literal debrief text → data tokens (`{cp:…}`, `{txn:…}`) the extractor resolves.** Pros: a tap from a debrief claim to its transaction. Cons: extractor and web work for a link the debrief reads fine without.

## Senior analyst game (design)

- **A queue seen one client at a time → five clients in tabs, decided together at the end of the day.** Pros: clients can be compared side by side, and a decision can change until the day ends. Cons: the player keeps every client and all their alerts in mind at once, which playtests found tiring rather than fun, and a fixed five allows elimination.
- **A close brings the client back on a new alert → a close is final.** Pros: simpler, and a closed client asks for nothing more. Cons: the last client left is the launderer, and closing the launderer before they do anything would lose the game with nothing to have seen.
- **A clock per day → a clock per client, or none.** Pros: per client, everyone gets the same look; none, no pressure on a new player. Cons: per client, a long queue costs nothing, so there's no reason to clear false alarms quickly; none, every client can be read in full and the queue never matters.
- **No written reasons → a short reason per decision, graded by Jev at the end.** Pros: explaining is part of the real job, and a lucky guess scores less. Cons: typing breaks the pace, the score waits on a model and moves little, and players dispute an AI's grade.
- **Points as a count of alerts closed → an equal share per client.** Pros: a client with many alerts doesn't outweigh the rest. Cons: harder to explain than one point per alert, for a difference that only ranks games within a bracket.
- **Few case rules → limits on returns, a minimum length for alerts, an innocent client who also comes back.** Pros: every case plays evenly. Cons: each one constrains real data before playing has shown a problem, and a rule is easier to add than to remove.

- **One equal-suspicion call → averaged over all 120 orders of the five clients.** Pros: removes Jev's preference for what it reads first and its call-to-call noise. Cons: 120 calls and an averaging step for a check that only needs to catch a clear giveaway.
- **Equal suspicion at 0.5 confidence → three bands on the averaged top share (pass, human review, fail).** Pros: a borderline result gets a person's look. Cons: another state and threshold to calibrate for a gate that runs once per version.

## Architecture (design step 3)

- **A seen `Idempotency-Key` → `422` when reused with a different body.** Pros: catches a client that reuses keys by mistake. Cons: one more comparison on every retry, for a case the app never produces (one key per intent).
- **Stored retry responses → rebuilding them by replaying actions up to their sequence number.** Pros: no stored bodies (at most about 8 × 100 KB per game). Cons: a code change could change a retry's bytes.
- **Reason cap at the request → `Rejected::ReasonTooLong` in `game::apply` (`422`).** Pros: every rule in one place. Cons: the length isn't a game rule, and a lower cap would refuse stored actions on replay.
- **Whole view → deltas by sequence number.** Pros: smaller responses as days accumulate. Cons: the app merges and syncs state, with missed-delta and reordering bugs, to save a few KB. Worth it only for far larger scenarios or live multiplayer; `?since_version=n` could be added then without changing the default.
- **`rusqlite` → `sqlx`.** Pros: natively async, compile-time checked queries. Cons: those checks need a database or offline query data at build time.

## Implementation plan (step 4)

### A3, disguise

- **Time warp that may merge minutes → pushing a collided minute to the next free one.** Pros: transactions that were apart never share a time. Cons: the map depends on which minutes the data uses; near midnight it runs out of room and needs a backward pass; the ±90-minute bound no longer holds.

### A4b and A4c, extraction

- **Hidden hops end at *k* → keep later hops in the debrief, with lint relaxed.** Pros: the graph shows where the money finally went. Cons: those hops are outside anything the player could act on, read as something missed, and crowd a phone-sized graph.
- **Build refuses on lint problems → write whatever the join gives and leave lint to CI.** Pros: a failing build's JSON can be read. Cons: the failing file takes the version number, and the build's output no longer means the file is ready.

### A5, baselines

- **Spike's transaction count → the money-in/money-out chart's rule (money in at the amount received, transfers within a client left out).** Pros: the numbers a player reads on the chart. Cons: departs from the spike that A6 checks against.
- **Spike's one-off (counterparty, amount) pairs → counterparties seen in exactly one transaction.** Pros: closer to the name and to "pay once and never return". Cons: departs from the spike, and scores decoys whose regular payees vary their amounts lower, so a scenario the spike passed could fail.
- **No reference baseline → a sixth baseline, "most unusual references" (DESIGN.md §5.1).** Pros: an automatic check that references don't single out the launderer, which a reader is poor at spotting. Cons: a one-off counterparty almost always has a one-off reference, so it mostly repeats the one-off baseline.

### Track C, web

- **Screen in the hash → resuming only through the case list's `game_id`.** Pros: no URL handling. Cons: a refresh drops the player on the case list (DESIGN.md §4).
- **Latest day first, each day forward → strictly newest first.** Pros: one rule, like most banking feeds. Cons: a day's sequence reads backwards.
- **File SAR on the card → the design's dropdown of candidates beside End day.** Pros: one control, closest to DESIGN.md §2. Cons: it names the client away from the transactions being read.
- **Debrief on its own route → inline under the verdict.** Pros: no second `GET` of the game. Cons: a refresh loses the debrief.
- **Six tabs → a seventh tab with every client's transactions.** Pros: one place to scan the day. Cons: every signal is read per client, and it's a seventh label in a phone's tab strip.
- **Open tab in React state → in the hash (`#/games/{id}/clients/{C}`).** Pros: a refresh keeps the tab. Cons: more routing code, and a route change could remount the screen and refetch.

### M2, theme

- **Desk lettered like a console → amber terminal (black, amber mono text, solid amber buttons).** Pros: the most literal finance-terminal look; densest. Cons: amber body text tires over a whole game; all-capital alerts flatten hierarchy.
- **→ green phosphor console (scanlines, glow, grid backdrop).** Pros: the most game-like atmosphere. Cons: glow and scanlines cost contrast; reads as hacker more than banker.
- **→ the desk with a sans-serif body (Inter), mono only for figures, or only for headings and labels.** Pros: long text (briefing, debrief) is easier to read on a phone. Cons: less of the terminal feel the game wants.

### Server

- **Whether a game counts is stored when it starts → worked out from the tester list when ranking.** Pros: no column. Cons: a tester's old games would enter the ranking once they leave the list.
- **Testers are listed by email in a server secret → a flag on the account in the database.** Pros: takes effect without a deploy, survives a changed email. Cons: needs a way to edit the live database, which nothing else does.
- **A method a path doesn't have is `404` → axum's default `405` with `Allow`.** Pros: accurate HTTP, no router setting. Cons: the only error without an `ApiError` body.
- **Grading at game end → each decision graded as its day ends.** Pros: the score is ready the moment the game ends; calls are spread over the game. Cons: a model call during play (PRD §5), calls paid for games abandoned halfway, and only a few seconds saved.
- **Grading at game end → on demand when the debrief opens.** Pros: no work for a debrief never opened. Cons: the player waits for grading on the screen, and a failure needs the player to come back.
- **Grading in the server → a separate grading service.** Pros: grading load scales apart from the API. Cons: one Fly machine and one SQLite writer, so a second service adds deploys and moving parts for about five requests a game.
- **A reason's credit in three bands (0, 0.5, 1) → Jev's probability as it comes.** Pros: finer grading of a partly right reason. Cons: run-to-run model noise of a few hundredths could rank one player above another, and a score is harder to explain.

- **Session token in browser storage → an `HttpOnly` cookie.** Pros: a script injected into the page couldn't read it. Cons: needs protection against cross-site requests, and a later native app would still need the header.
- **Our own code flow with Google → Google's sign-in button script.** Pros: less code. Cons: runs a third party's script on every page, and Google's look instead of ours.
- **Our own accounts table → a hosted sign-in service (Auth0, Clerk).** Pros: many providers and email sign-up at once. Cons: another account and dependency holding players' emails, for one button.

### Track D, deploy

- **Fly.io → Railway.** Pros: easiest setup, volumes, similar cost. Cons: less control over machines and regions. The closest second; moving is a config change.
- **Fly.io → a VPS (e.g. Hetzner).** Pros: cheapest, full control. Cons: TLS, OS updates, backups and the deploy script are ours.
- **Fly.io → Render.** Pros: easy. Cons: the free tier sleeps (cold starts on a phone); a persistent disk is paid only.
- **Fly.io → Cloudflare Workers with Durable Objects.** Pros: a natural home for multiplayer rooms. Cons: rewrites the axum server for workers-rs and ties the game to one platform.
- **Fly.io → hosted sync backends (Firebase, Supabase Realtime, Convex).** Not viable: they assume a connection and hold the game state, the opposite of offline play.
- **Scenarios in the image → copied onto the volume (`fly ssh`, `fly sftp`).** Pros: a content change needs no image build. Cons: deployed files and image drift apart, and a bad file is found only at restart, not by CI.
- **Backups by volume snapshots → a scheduled `sqlite3 .backup` kept as an Actions artifact.** Pros: a copy away from Fly. Cons: a public repository's artifacts are downloadable by anyone; puts `sqlite3` in the image.
- **Backups by volume snapshots → Litestream to object storage.** Pros: point-in-time, off-host restore. Cons: another account, credential and process. Worth it once the data matters more than a day's games.

## Verification (step 4 on)

- **Vertical slices with no line budget → a soft budget (about 300 lines of non-test code and 300 of tests).** Pros: a quick signal of review load. Cons: pushes splits that leave a slice unverifiable end to end, and penalises the tests that make a light review safe.
- **Red run in the PR description → a test-only commit before each fix.** Pros: visible in history. Cons: lost on squash merge; extra ceremony for the same audit.

## Contract (M0)

- **Loader sorts → lint refuses unsorted files.** Pros: the loader stays parse-only. Cons: a correct file fails on something cosmetic, and every extractor must write in this exact order.
- **Lint only in CI → also at server load.** Pros: catches a file that reached `main` without CI. Cons: a second gate doing the first one's job; a bad file should fail review, not a deploy.
- **`f64` amounts → decimal strings (`rust_decimal`).** Pros: exact. Cons: parsing on both sides, strings in charts, and exactness the rate table can't back.
- **Admin CI on this repository's `main` → a pinned commit bumped by hand or bot.** Pros: reproducible runs; a change here can't turn admin CI red. Cons: a bump for every lint change, and a forgotten bump passes files the deployed server's lint would refuse.
- **Players finish the version they started → saved games move to the new version.** Pros: one version to support; every fix reaches every player. Cons: a decision made on day 3 was about the payments shown on day 3, so if they change, its reason may not make sense, the right answer may differ, and a stored score no longer matches its debrief.
- **A change of game flow clears the games on it → the code keeps every old flow, switched by settings in the scenario file.** Pros: nobody loses a game. Cons: a change as big as day batches with reasons means two games in the code, each to test and keep working, for a few saved games.
- **Old versions stay until the flow changes → retired after a set time.** Pros: old formats can be dropped sooner. Cons: ends unfinished games and loses the debriefs of finished ones, to save little: 100 files load in under 0.1 s and use 35 MB.
