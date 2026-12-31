# PRD: Clean Money Moves

## 1. Motivation

This game offers hands-on challenges that build your ability to detect money laundering. The player reads real-looking transaction data and has to work out who is laundering money with the same limited view a real investigator gets. Each case should teach something concrete: what a real red flag looks like, and which "suspicious-looking" patterns aren't red flags. Winning should come from deduction, not from luck.

Longer term, the game should also improve detection itself. Anonymized multiplayer games show which laundering strategies get past human investigators and which red flags players catch, which can surface patterns nobody has thought of yet and help train detection against them. The aim is to keep up with the latest laundering techniques and counter-techniques. Phase 1 collects nothing (§9), but shouldn't make this hard later.

Two modes:

- **Single player (Phase 1):** You're an AML analyst, and clients reach your desk as alerts come in. Nearly all of them are false alarms, and one client is laundering money. Clear the false alarms, and report the launderer while the laundering is happening.
- **Multiplayer (Phase 2):** An Among Us-style social deduction game. Friends watch each other's transactions while also running their own finances, and one of them is the launderer.

**Multiplayer is the main product.** Single player is the practice mode: you're just a banker, and it's where you learn to read the data and get good before playing against friends. That's why it stays deliberately minimal. It's still built first, because multiplayer builds on it.

## 2. Glossary

| Term | Meaning in this game |
|---|---|
| **AML** | Anti-money laundering. |
| **SAR** | Suspicious Activity Report. In this game, filing a SAR means "I think this client is the launderer." It's the player's only accusation action. |
| **KYC** | Know Your Customer. Each client's KYC card holds who they are and the activity they declared they'd have, which is the baseline an analyst compares against. |
| **Alert** | A lead raised by the bank's transaction monitoring when a rule's threshold is breached. An alert is not a verdict: most are false positives, and laundering can go unalerted. |
| **EDD** | Enhanced Due Diligence. In this game, simplified to keeping a client under watch for another day. |
| **Close** | Settling a client's current alerts as innocent. A new alert brings the client back. |
| **Queue** | The clients waiting to be seen on a day. |
| **Bracket** | The score band set by when, and on which attempt, the launderer is caught (§3.6). |
| **Jev** | TypeSafe's decision model, called through OpenRouter's Decisions API: given written criteria, it returns probabilities rather than generated text. It checks scenarios (§6). |
| **Launderer** | The one client whose activity includes laundering. |
| **Decoy** | An innocent client designed to trigger a common *misconception* about red flags (see §4.2). |
| **Cash-out** | The day the launderer's scheme completes and the money is gone. The game ends that morning if the launderer hasn't been caught. |
| **AMLworld / HI-Small** | A public synthetic transaction dataset from IBM ("Realistic Synthetic Financial Transactions for Anti-Money Laundering Models", Altman et al., 2023). It's on Kaggle as *IBM Transactions for Anti Money Laundering (AML)*. HI-Small is the small, high-illicit-ratio variant. Every transaction has a ground-truth `Is Laundering` label. |

## 3. Phase 1: Single-player mode

### 3.1 Premise

You're an AML analyst at one bank. When the bank's transaction monitoring raises an alert on a client, that client comes to your desk. Most alerts turn out to be nothing. **Exactly one client is laundering money**, and you don't know whether you've met them yet.

Each client has a KYC card and alerts. You see every transaction that touches your bank, and nothing your clients do at other banks. That's intentional, because real banks can't either.

You see **one client at a time** and decide before you see the next: close their alerts, keep watching, or report them. Close the innocent ones the day they come up, and report the launderer while they're laundering, **before they cash out**.

The number of clients varies by case, and the game never says how many there are, how many are still to come, or when it ends. So there's never a last client to pick by elimination.

### 3.2 Day structure

The game starts on day 1 and moves **one day at a time**. A day is a queue of clients:

1. If it's the cash-out day, the money is gone and the game ends (§3.5).
2. Clients whose alerts have all stopped leave the queue. Alerts nobody closed earn nothing.
3. Clients with a new alert join the back of the queue. The clients kept from the day before stay ahead of them, in the order they came.
4. If the queue is empty, the game skips to the next day with someone in it.
5. The player presses start and handles each client in turn. The day ends when everyone in the queue has been seen, or when the clock runs out.

**The clock is the same length every day, however many clients are waiting.** An analyst has a fixed day, not a fixed time per client, and that's the reason to decide quickly and well. **Default:** two minutes, set in playtests. When it runs out, everyone not yet decided waits until tomorrow; nothing else is lost. Each day waits for the player to press start, so leaving the app costs at most the day it was left on. Guided practice has no clock.

The screen shows the day, the time left and how many clients are still waiting, never who they are.

### 3.3 Decisions

For the client in front of them, the player picks one:

- **Keep watching (EDD).** The client is back tomorrow, if they still have an alert. EDD is simplified to "wait and see whether the activity continues": there are no requests for information or documents.
- **Close.** "I've seen these alerts, and there's an ordinary explanation." It settles every alert the client has that day. Later updates to those alerts stay quiet. A **new** alert (§3.8) brings the client back, with only what hasn't been settled.
- **Report (SAR).** "This client is laundering money." It settles the alerts too. At most **one a day** and **two a game**.

The result shows at once:

| Decision | Launderer, from the day the laundering starts | Anyone else, or the launderer before that day |
|---|---|---|
| Close | The game ends: **closed the launderer** | A point for each alert settled |
| Report | The game ends: **caught** | No points, and one report used. The second wrong one ends the game: **out of reports** |

- **Closing the launderer before the laundering starts is right:** there's nothing to find yet, and the laundering brings them back with a new alert (§4.2).
- **A wrong report reads the same for everyone:** nothing illegal in what you've seen so far. It never says a client is innocent for good.
- There are no written reasons. Explaining a decision is part of the real job, but typing it slows the game down, moves the score little, and leaves the player arguing with a grader. The debrief explains instead.

### 3.4 Game flow

The launderer comes first: once the laundering has started, any decision that settles them ends the game. Everything else only changes the queue, which drops the clients who are done and adds the ones with something new.

The game ends when:

1. the launderer is reported (**caught**)
2. the launderer is closed while laundering (**closed the launderer**)
3. a second report is wrong (**out of reports**)
4. the cash-out day arrives (**money gone**)
5. the player **gives up**, which they can do at any time

Every ending goes to the debrief.

### 3.5 Cash-out (timing pressure)

- Every scenario has a hidden **cash-out day *k***, tied to the data: by default, the day of the launderer's final laundering transaction in the pattern. It's revealed in the debrief, with the transaction that marks it.
- *k* is the only timing number. The last day the player can act is *k* − 1, and the game ends on the morning of day *k*: "the money's gone." Day *k*'s transactions are shown only in the debrief.
- The player is told that cash-out exists, **as a general rule only**: "the launderer will cash out at some point, so catch them as early as you can." No day, no hint, and no countdown to it. **The UI never shows the total number of days** ("Day 5", never "Day 5 of 7"), because that would reveal *k*.
- Scenario requirement: there must be enough signal to report the launderer with good reason **by day *k* − 1** (§4.2).

### 3.6 Scoring

**The catch sets the bracket, and the alerts closed set the score within it.** Brackets never overlap, so:

- any catch scores more than any game where the launderer isn't caught
- any catch on the first report scores more than any on the second
- on the same report, a catch on day *d* scores more than a catch on day *d* + 1

So letting the launderer run to collect more alerts never pays.

**Brackets.** Let S be the day the laundering starts and D = *k* − 1. Before S there's nothing to catch. A catch can come on the first report from S to D, or on the second from S to D (from day 2 if S is day 1, since a day takes one report). Each of those is a bracket 100 points wide, in this order: first report from S (highest) to D, second report from its first day to D, then not caught (0–99).

**Within a bracket.** One point for each alert closed on anyone but the laundering launderer, however many alerts the client has: it's a ticket queue, and closing a ticket is what earns credit. An alert that stops by itself, is reported, or is still being watched earns nothing.

Score = bracket floor + ⌊99 × alerts closed ÷ alerts that came up⌋. *Alerts that came up* are all those opened by the day the game ends, less two kinds: the ones raised by the laundering, and the ones of clients still waiting unseen when it ends. If none came up, the score is the bracket's floor.

**Example: laundering starts on day 2 and *k* = 5,** so S = 2 and D = 4:

| Bracket | Points |
|---|---|
| 1st report, day 2 | 600–699 |
| 1st report, day 3 | 500–599 |
| 1st report, day 4 | 400–499 |
| 2nd report, day 2 | 300–399 |
| 2nd report, day 3 | 200–299 |
| 2nd report, day 4 | 100–199 |
| Not caught | 0–99 |

- Day 1: client A has 2 alerts and is closed: **2 points**. Client B has 1 and is kept.
- Day 2: B's alert has stopped: **0**. Client C has 3 alerts and is reported, wrongly: **0**, and one report is used.
- Day 3: A is back with 1 new alert and is closed: **1 point**. Client E, the launderer, arrived on day 2 behind C, was kept, and is now reported: caught on the second report, day 3.

3 of the 7 alerts that came up were closed, so the score is 200 + ⌊99 × 3 ÷ 7⌋ = **242**.

Scores compare only within a scenario. Ranking scores across players is out of scope (§9).

### 3.7 What the player sees

1. **KYC card, one per client:** name; individual or business, and business category; number of accounts at the bank; **expected activity** declared at onboarding (daily money in and out, usual payment formats, the usual kind of counterparties, source of funds). The card always shows two lines of it, the money in and out a day and who they deal with.
   - **No card, read alone, may look more suspicious than another.** The signal comes only from comparing the card with the activity.
   - Every alert on an innocent client has an innocent explanation visible in that client's card or history. That's what makes closing a judgement and not a guess.
2. **Alerts** (§3.8) the player hasn't settled yet, one short line each: what was measured, the rule, and a "new" or "updated" marker, most recently updated at the top. Where the rule measures against the client's normal activity, the line gives what the KYC card expects beside what happened, so it says why it's suspicious without a look back at the card. A client who comes back shows when they were last closed or reported. A tap on an alert shows the measured numbers against the threshold, and who it counted in the days it measured: a row per counterparty, opening into its payments: those first seen that day, then those first seen earlier in the days it measured, then the rest, each with the most money first.
3. **Transaction feed** for the client in front of the player, since day 1. For each transaction, show **every column the dataset provides**: timestamp, sending and receiving bank and account, amount paid and payment currency, amount received and receiving currency, payment format. A payment, and a counterparty paid in one currency, shows the amount in the currency it was made in, with the bank's home currency beside it when that differs.
   - **The payments the day's alerts single out are marked red** (§3.8), in the feed, the counterparty list and the graph. The feed can be filtered to alerted transactions only, singled out or not.
   - **Counterparty display:** if the counterparty is another of your clients, show their name. Otherwise show a generated counterparty name plus the bank, e.g. `Kestrel Freight Ltd @ Harbor Federal`, as a real bank would see it. The same external account must get the same name every time, so the player can notice repeat counterparties. Names carry no signal (§4.4). A name says what the counterparty does, so a row doesn't repeat the payment reference.
   - **Grouped by counterparty.** A client's day is a list of who moved money that day, most recently active first: one row per counterparty with the direction, the number of payments, their total since day 1 and a "new" badge on its first day. A row opens into its payments. Past 8 rows (tunable) the rest fold, and so do the counterparties quiet that day. Nothing is dropped, and every payment with every column is always one tap away.
   - **What shows first.** The day buttons, the KYC card, the alerts, the counterparty list and the graph are on show, with the three decisions always in reach. The full payment table is folded until asked for.
   - **Payment reference** on every transaction, as a real bank would see it: a short, unverified reference typed by the payer (e.g. `INV 2210`, `LESSONS x10`), a merchant name for card payments, nothing for cash. No quantities, prices or invoice values. Every transaction gets one, the launderer's included, and references carry no signal on their own (see DECISIONS.md).
   - Crypto or Bitcoin transactions appear like any other transaction, with currency and format shown. There's no special mechanic for how exchanges work.
4. **Counterparty graph, per client.** The client's accounts sit in the middle, senders on the left, recipients on the right, and counterparties that do both underneath. Each edge is labeled with amount, currency, payment format, and day and time (or count, total and day range for repeat payments). A **day window** shows how the graph looks through any day so far. It's built only from transactions already shown.
   - **Edges with a payment the day's alerts single out are red.** The graph opens either on the counterparties in the client's alerts, with the rest collapsed into one node (e.g. "31 other counterparties · £48k") and a "show all" toggle, or on every counterparty. That default is one setting for the whole game: collapsed only if the shipped alerts show every v1 launderer's pattern by day *k* − 1 (DECISIONS.md).
5. **The full payment table:** every payment since day 1, sortable and filterable by direction, format, currency, counterparty and alerted or not.
6. **Help, just in time.** A new player knows nothing about AML. Each thing is explained where it comes up, in plain words, instead of being taught up front:
   - **Guided practice** is one case played step by step: a coach lights one part of the screen at a time, says what to tap, and asks the player to think before each decision. Everything else is blocked. Everyone takes the same path and gets the same score. **Hints** belong to it only. A ranked case shows none: whoever plays one is expected to know the game.
   - **Words:** an underlined word says what it means in a one-sentence bubble when tapped. An alert opens into what its rule looks for.
   - **Help page** (always available): one short page with the rules and the credits. It must not give away any specific scenario.
   - Red flags against traps are taught by guided practice and the debrief, not by a list.
7. **Tools, and noisy leads.** The player gets tools that organize visible data (graph, grouping, a first-appearance marker for counterparties, filters, the day window). Alerts are the bank's monitoring output and are deliberately noisy: they fire on legitimate activity and can miss laundering. Nothing else ranks or scores clients.

### 3.8 Alerts

- Alerts come from a **fixed, versioned rulebook of deterministic threshold rules**, modeled on the scenarios commercial monitoring systems run. They're computed when a scenario is built, from the transactions the scenario ships. They're never written by hand and never read the laundering labels.
- Every rule has fixed parameters (amounts in USD-equivalent), the same for every scenario. A scenario changes its data (thinning, choice of decoys), never the rules.
- **An alert belongs to one client and one rule, and covers a window of days.** It holds one or more transactions, and one transaction can belong to several alerts. The window decides whether the rule's condition is met, and it's checked every day. An alert is "new" on a day whose condition wasn't met the day before, and "updated" on a day whose condition was, even when the names or amounts behind it change. A day that meets the condition without a payment of its own keeps the alert open but leaves it unmarked. An alert's line and list count only the payments that meet the condition that day. Inside an alert, a counterparty or payment is tagged "new" only when it's from that day. An alert on day *d* uses only transactions through day *d*; a later update reaches the player only on its own day.
- **An alert singles out the payments its rule is about**: for a funnel, those with a new counterparty; for similar or round amounts and foreign activity, which hold only payments of that kind, all of them. The other rules (rapid movement, above expected profile, change from previous) measure the client's whole day, so they single out none. Only these turn red, because an alert that holds a whole day would mark nearly everything.
- Alerts are raised on every client, settled or not. The player only sees the ones they haven't settled.
- Each alert's rationale states the rule and the measured numbers against the threshold, e.g. "84% of £33k received went out within days 2–3 (rule: 80%)." More out than in is a multiple, e.g. "78.8× as much went out as came in". Amounts are rounded; the payments an alert lists keep their exact ones. Amounts are in the bank's home currency, as on the KYC card, and the thresholds below are converted to it.

The rulebook (**Default** parameters, tuned per rulebook version in playtests):

| Rule | Modeled on | Fires when |
|---|---|---|
| Rapid movement of funds | Rapid Movement of Funds | ≥ 80% of money in goes out within 2 days, with money in ≥ $10,000 |
| Funnel in | Rapid Movement of Funds: Funds Transfers (many-to-one) | ≥ 5 distinct senders within 3 days, ≥ 3 of them new to the client |
| Funnel out | Rapid Movement of Funds: Funds Transfers (one-to-many) | ≥ 5 distinct recipients within 3 days, ≥ 3 of them new to the client |
| Activity above expected profile | Anticipatory Profile: Expected Activity | a day's money in or out is > 150% of the KYC card's expected daily amount |
| Change from previous activity | Significant Change from Previous Average Activity | a day's volume is ≥ 3× the client's average over the previous days, and ≥ $10,000 |
| Same or similar amounts | Deposits/Withdrawals in Same or Similar Amounts | ≥ 3 payments within 5% of each other within 3 days, together ≥ $10,000 |
| Round amounts | Transactions in Round Amounts | ≥ 3 payments in exact multiples of $1,000 within 3 days |
| Foreign activity | Significant Change from Previous Foreign Activity | a day's foreign-currency volume is ≥ 3× the client's previous average, and ≥ $10,000 |

There's **no structuring or large-cash alert.** AMLworld doesn't model reporting thresholds or structuring, and its laundering moves no cash, so those rules would only ever fire on innocent clients: a tell that carries across scenarios. Cash stays visible as a payment format.

### 3.9 Debrief (end of game, win or lose)

This is where most of the learning happens.

**The debrief is being redesigned separately for the flow above.** Until that's agreed, it keeps the parts below, without anything that rests on a written reason: the player's own reasons, the credit for them, and the tailored feedback. 

One page, in this order:

- **The result:** how the game ended, who the launderer was, and the score, which opens into the bracket and why, and each client's points.
- **The trail:** the launderer's story day by day, up to the cash-out, with the player's own moves on it. It's only about the launderer. Each day gives, in this order:
  1. the alert that opened on the launderer that day, in plain words
  2. what set it off, and what it meant
  3. on the first day with enough evidence only: "You could have reported it here", with a strong reason for doing so
  4. what the player did about the launderer that day

  The days after the player's part ended (they reported or closed the launderer, gave up, or ran out of reports or days) come under their own heading, with no move. The trail ends with where the money was going.
- **The other clients:** for each one the player met, what the player did, the day and their reason, next to the right reason.
- **The money flow:** a small graph of the laundering, **including the hops that were hidden from you at other banks**, with the typology (e.g. *fan-in*, *fan-out*, *cycle*, *scatter-gather*, *gather-scatter*, *bipartite*, *stack*) and a short plain-English explanation of it.
- **Every payment,** folded shut, for the curious: the launderer's history with the laundering marked, from the dataset's ground truth.
- **Tailored feedback on your reasons.** Example: "You flagged Client C for its burst of new senders on day 5. That was a one-day event with no money moving on; the real signal was ___."

**How the debrief is produced:**
- Everything listed above except the tailored feedback is **deterministic**, built straight from the scenario file and the game.
- The tailored feedback comes from **one batched LLM call (Claude API) at game end**. That call is the only LLM use in the product; there's none during gameplay, and it never affects the score (Jev's grading sets the reason credits). Its context is:
  - the scenario's ground truth: the launderer, the laundering transactions, the typology, the cash-out day, the right decision and the reason criteria for each client, and each decoy's misconception and explanation
  - the player's decisions: each client, day, decision, reason and its credit
- Feedback must be grounded in the scenario's ground truth. It shouldn't invent facts or mention transactions that don't exist.
- If the player made no decision with a reason (every client left open), the LLM call is skipped.
- If the call fails, the deterministic debrief is still shown.

### 3.10 Onboarding

A new game opens on the case's story and a Start button, with nothing to learn first. The rest is explained just in time (§3.7). The decisions are labeled **Keep watching**, **Close** and **Report**: plain words for EDD, a close and a SAR. An alert is described as a lead, and "many" alerts as false alarms, never "most", which gives too much away.

### 3.11 Rules summary (canonical)

1. Exactly 1 launderer. The number of clients varies by case, and the player is never told it.
2. The game starts on day 1. A client joins the queue with a new alert and leaves when they're closed, reported, or have no alert left.
3. The player sees one client at a time and decides before seeing the next: keep watching, close or report. At most 1 report a day and 2 a game.
4. Closing or reporting settles the alerts the client has that day. Updates to them stay quiet; a new alert brings the client back.
5. Each day has the same fixed clock. When it runs out, everyone undecided waits until tomorrow.
6. A day with an empty queue is skipped.
7. You see only transactions where at least one side is an account at your bank.
8. All transactions are legal and go through. You can't block or deny anything.
9. The launderer cashes out on day *k*, which is hidden. The last day you can decide is *k* − 1.
10. The game ends when you report the launderer while they're laundering (won), close them while they're laundering, file a second wrong report, reach the morning of day *k*, or give up. The player is told at once.
11. The score: the catch (which report, and the day) sets a bracket; the alerts closed set the score within it (§3.6).

## 4. Scenario data: from AMLworld to a playable case

### 4.1 Tech spike (do this first)

Goal: learn what the data supports before locking in the gameplay numbers. Analysis and visualization are throwaway Python (§5).

1. Load HI-Small (`HI-Small_Trans.csv`; the patterns file `HI-Small_Patterns.txt` lists laundering attempts and their typology). **Check the actual columns, currencies, payment formats (including whether there's Bitcoin or crypto), and date range, rather than relying on published figures.** Published figures to check against (see §12):
   - about 5.08M transactions, about 5.2K of them labeled laundering (~0.1%)
   - about 515K accounts across about 20K banks
   - transactions dated roughly Sep 1–18, 2022
   - 8 laundering patterns: fan-in, fan-out, bipartite, stack, random, cycle, scatter-gather, gather-scatter
2. **Keep everything.** Keep all columns and all currencies. Don't filter anything out. Note how to convert foreign-currency amounts to USD (e.g. from paid vs. received amounts, or a fixed rate table).
3. Model the data as a graph: nodes are accounts, edges are transactions.
4. Pick a bank and look at its customers. For each candidate launderer: how many of their transactions are labeled laundering, over how many days, and what typology? How much of the pattern is visible from that one bank? On which day could a careful player first reasonably suspect them, and what's the cash-out day?
5. Build visualizations: one laundering pattern with the bank boundary drawn, plus a few innocent high-activity accounts for contrast.
6. Report: how many days of data there are, how many candidate (bank, launderer) pairs exist, and how many good decoys each has.

### 4.2 Scenario selection criteria

A good scenario has:
- one launderer whose laundering is **at least partly visible** from your bank
- enough signal to report the launderer with good reason **before cash-out** (by day *k* − 1), with k ≥ 3
- innocent clients from the same bank, as many as the case needs, including **at least 2 hard decoys**. **Each decoy targets a specific misconception** about red flags, e.g. "high volume means suspicious," "cash-heavy means suspicious," "lots of counterparties means suspicious," "a burst of new senders in one day means fan-in," "foreign currency means suspicious." Record the misconception, because the debrief uses it.
- a launderer who **isn't** the most extreme client on any single simple metric, the number of alerts included (see §6, heuristic baselines)
- for every innocent client, an innocent explanation in their KYC card or history for each of their alerts
- a KYC card and name for every client that carry no signal read alone
- alerts that keep the launderer in play, checked by lint (§6):
  1. on every day with laundering before *k*, the launderer has an alert
  2. on the day the laundering starts, at least one of them is new, so a player who closed the launderer earlier sees them again
  3. from that day to *k* − 1, the launderer has an alert opened since the laundering started, so they never drop out of the queue

These are the only rules on when clients alert. Anything else that playing shows a need for is added then. A case is always a subset of the dataset, so a case that breaks one is fixed by choosing which background payments to ship.

### 4.3 Authoring workflow

Scenarios are **hand-curated with AI help, not generated at runtime.** Candidate scenarios are drafted with AI help from the spike results, then reviewed and edited by hand before being frozen as versioned files. Target: **3 scenarios** for v1.

Each scenario file needs:
- the clients (name, KYC card with expected activity, accounts)
- every transaction, with all dataset columns plus the ground-truth label
- external counterparty names
- a payment reference for every transaction
- the cash-out day *k*
- the launderer
- the typology and its explanation, plus the hidden hops for the debrief graph
- each decoy's misconception and its explanation
- the trail: what happened on the launderer each day up to the cash-out, and the first day with enough evidence to report it
- the alerts, computed from the shipped transactions by the rulebook version it names

### 4.4 Naming

Swap dataset IDs for readable fake names, generated deterministically. Names must not hint at anything. Business names should match their profile category.

## 5. Technical requirements

- **Language:** Rust for everything authoritative: game logic, hidden information, scenario extraction (dataset → scenario files) and the API. **TypeScript only for the browser app, which displays and never decides.** **Python is fine for throwaway analysis and visualization notebooks**, i.e. anything that isn't part of the core product.
- **Web:** an axum JSON API and a mobile-first TypeScript (React) browser app that holds the days already released and draws them locally. The north star is an app-store mobile app (out of scope now), wrapping the same app or reusing the same API. axum supports SSE and WebSockets natively for multiplayer later. Details: `docs/DESIGN.md` §6.
- **No model calls in the game.** The score is worked out from the decisions alone. Jev only checks scenarios before they ship (§6). API keys stay on the server.
- **Hidden information stays on the server.** The browser never receives the launderer's identity, laundering labels, the cash-out day, when the laundering starts, how many clients there are, clients who haven't come up yet, or future days' transactions and alert updates before the debrief.
- **Fast and available:** almost everything the player does feels instant, the score included, and normal play meets no errors. The targets are in `docs/DESIGN.md` §3.
- **Durable sessions:** a game in progress survives a page refresh, a server restart and a deploy. Every request is authorized with a session token, and a player can only reach their own games.
- **Practice needs no sign-in; ranked cases do.** Anyone can play guided practice as a guest, and start it over. Signing in with Google opens the ranked cases, each played once, keeps a player's games across devices and gives them a unique alias, the only name other players may see. The email address is stored and never shown; a privacy page says what's kept. Testers are signed-in players who can also start a ranked case over; their games never count towards a ranking.
- Architecture, storage, and data flow are settled in the design review (§10, step 3) before implementation.

## 6. Testing and evals

- **Unit tests** for the game rules: visibility, grouping (no transaction dropped), money-in, money-out and net-flow totals, the queue (who joins, stays, leaves and comes back, and skipped days), the decision rules (one report a day, two a game, only on the client in front), the clock running out, every ending, cash-out timing, scoring (every bracket boundary), and each alert rule at and just past its threshold.
- **Scenario lint:** for every scenario file, check that there's exactly 1 launderer, a first day with enough evidence that the player can act on, a trail, alerts that match the rulebook's output, the three alert rules in §4.2, only transactions the bank can see, at least 1 laundering transaction visible before day *k*, and every decoy has its misconception and explanation.
- **Heuristic baselines:** run simple strategies against each scenario: "SAR the highest-volume client," "most cash," "most unique counterparties," "most foreign currency," "most alerts." **If any of them wins on the first SAR, the scenario is too easy** and should be redone. Check day by day: a baseline files on each day *d* from the day the laundering starts, or day 2 if that's later, to *k* − 1, using only days 1..*d*.
- **A Jev check, in the admin repository** (it reads private scenario content). It runs once per scenario version, as a gate before freeze. Its result is stored next to the scenario file with a hash of exactly what was sent and the dated Jev snapshot, so admin CI checks the hash and calls no model.
  - **Equal suspicion: does the authored content give the launderer away?** One Jev `choice` call over the clients ("which one is laundering money?"), fed only authored content: the briefing, the client names, the KYC cards (expected activity included), and each client's counterparty names and payment references, listed once each. No amounts, currencies, days, countries or alerts, which come from the data, where days 1–2 may legitimately carry signal. The check fails at a confidence of 0.25 or more (Jev's measure of how far the top client stands above an even split: 0 is even, 1 is certain), or when the two most suspected clients hold 0.6 or more together. It is shown to fail once on a planted leak, a card written to give its client away, before it gates anything.

## 7. Success metrics

| Metric | Random-guess baseline | Target |
|---|---|---|
| **First-report accuracy** (correct, before cash-out) | 1 in the number of clients | **60–70%** |
| Overall solve rate (within 2 reports, before cash-out) | 2 in the number of clients | ~75–85% (follows from the first-report target) |
| Heuristic baselines win on the first SAR | — | never |
| Solo session length | — | 5–10 min |

The bar is first-SAR accuracy, measured in playtests. The second SAR is a safety net, not the main path. Because the target is set that high, the heuristic baselines and the Jev equal-suspicion check are what keep "solvable" from turning into "obvious."

## 8. Phase 2: Multiplayer (context only, don't build)

4–6 players. By day each runs a cash business; by night they're FBI operatives investigating each other. One player is the launderer. Each player watches 1–2 others and sees only their direct transactions, not the hops in between. Every player has to complete life payments (rent, insurance…). Falling 3 days behind gets you ejected, with interest charged daily until then. Voting: a majority (excluding the suspect) puts someone up for SAR, which gives everyone a full audit of that person. On a later night, a majority can eliminate them. The group has 2 SARs in total, and the last chance to file one is the second-to-last day. The launderer wins by surviving. **A watcher who correctly accuses the launderer earns bonus points**, since only someone watching a player can start a case against them. This suggests a scoreboard across multiple rounds. Whether each player has one watcher or two is undecided (see §11). Multiplayer transactions are **generated by players**, not taken from the dataset. The one Phase 1 requirement this creates: "who can see which transactions" should be a general rule, not hardcoded to "my bank."

## 9. Scope

**In scope (Phase 1):** day-by-day single-player game as an analyst (KYC cards, alerts from a rulebook, a queue seen one client at a time against a daily clock, the bracket score), 3 curated scenarios, words explained on a tap and a short help page, the debrief, a mobile-friendly web UI, durable sessions, signing in with Google, and the Jev check.

**Out of scope:** how crypto exchanges work (crypto transactions are shown, but there's no special mechanic for them); playing *as* the launderer in single player; a native mobile app; real EDD and CDD workflows (requests for information, documents); ranking scores across players (percentiles, leaderboards); denying or blocking transactions; signing in with an email and password or anyone but Google, progress tracking, analytics beyond counting players from the games already saved (DESIGN.md §6.11); any model call in the game; written reasons; an AI agent that plays scenarios end to end; cash-threshold reporting (CTR) and structuring, which need per-country rules and data that structures (a scenario-specific threshold, shown only where its cash clearly structures, is a possible extension); ML model training (GNN, GBDT, etc.); collecting multiplayer data.

## 10. Dev plan (Phase 1)

1. **Tech spike** (§4.1): data findings plus visualizations. *Checkpoint: review.*
2. **Scenario drafting** (§4.2–4.3): 3 scenarios, reviewed, frozen, passing scenario lint and heuristic baselines.
3. **Design:** architecture, data flow, and an end-to-end walkthrough of one scenario with edge cases (refresh mid-game, a SAR on the last day, ending every day without filing). *Checkpoint: design review.*
4. **Implementation:** one scenario playable end to end (intro → days → SAR → debrief), then the other two.
5. **Testing:** unit tests, scenario lint, heuristic baselines, the Jev checks, and manual playtests on a phone.

**Single-player milestones.** Single player grows in three milestones. Each starts with a PRD revision and a design checkpoint before any code:

1. **Senior analyst:** KYC cards, alerts, a queue of clients seen one at a time, and the bracket score. Specified in §3. Its design checkpoint revisits the agreed design (`docs/DESIGN.md`) where §3 changed it: the game state machine, the API and the view.
2. **Crypto:** crypto transactions and laundering scenarios that use them. Context only; not specified yet.
3. **Play the launderer:** cash out before automated detection catches you. Context only; not specified yet. It flips which side holds the hidden information.

## 11. Open questions

- Multiplayer: one watcher per player or two? Not urgent. Revisit after single-player playtests.

## 12. Resources

**Dataset and paper**
- Kaggle dataset, "IBM Transactions for Anti Money Laundering (AML)" (the current version; HI-Small is here): https://www.kaggle.com/datasets/ealtman2019/ibm-transactions-for-anti-money-laundering-aml
- IBM AML-Data repo (data description plus a link to the original data): https://github.com/IBM/AML-Data
- Paper: Altman et al., "Realistic Synthetic Financial Transactions for Anti-Money Laundering Models" (NeurIPS 2023 Datasets & Benchmarks): https://arxiv.org/abs/2306.16424
  - NeurIPS proceedings page: https://proceedings.neurips.cc/paper_files/paper/2023/hash/5f38404edff6f3f642d6fa5892479c42-Abstract.html
- IBM AMLSim (an older, separate AML simulator; reference only): https://github.com/IBM/AMLSim

**AML domain (for the help, guided practice and debrief wording)**
- FFIEC BSA/AML Examination Manual (US regulators' reference on CTRs, SARs, and red flags): https://bsaaml.ffiec.gov/manual
- FinCEN guidance on CTR aggregation: https://www.fincen.gov/resources/statutes-regulations/guidance/currency-transaction-report-aggregation-businesses-common
- Federal Reserve BSA/OFAC resources (SAR and CTR FAQs): https://www.federalreserve.gov/supervisionreg/topics/bsa.htm
- Oracle Financial Services, supported transaction-monitoring scenarios (the models for the alert rulebook, §3.8): https://docs.oracle.com/en/industries/financial-services/ofs-analytical-applications/compliance-agent-cloud/25.05.01/ofsug/supported-scenarios.html
- Oracle Financial Services Behavior Detection user guide (scenario logic in more depth): https://docs.oracle.com/en/industries/financial-services/ofs-analytical-applications/behavior-detection/8.1.2.9.0/bduge/user-guide.pdf

**Stack**
- axum: https://github.com/tokio-rs/axum
- React: https://react.dev · Vite: https://vite.dev · Capacitor (web app → app stores): https://capacitorjs.com
- Claude API (debrief call): https://docs.claude.com
- Jev on OpenRouter (Decisions API): https://openrouter.ai/docs/guides/community/jev · confidence: https://docs.typesafe.ai/confidence
