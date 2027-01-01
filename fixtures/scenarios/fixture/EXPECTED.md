# Fixture: expected values, worked out by hand

The tests for `crates/game` and `crates/server` assert against these numbers. They are worked out by hand from `v1.json`, never by running the code under test (DECISIONS.md, Verification). If the fixture changes, redo this file by hand first.

The fixture is PRD §3.6's worked example: five clients A to E, E the launderer, *k* = 5.

## Setup

- *k* = 5: the game opens at the end of day 2, the player decides at the end of days 2, 3 and 4, and the cash-out (`t36`) is at 00:50 on day 5.
- Launderer: **E** (Fixture School of Motoring). Decoys: A (cash), C (burst of senders), D (foreign currency, and a school trip whose money goes straight on to the tour operator). B is a quiet individual.
- Weekdays: day 1 Thursday, day 2 Friday, day 3 Saturday, day 4 Sunday, day 5 Monday.
- USD per unit: GBP 1.25, EUR 1.1, AUD 0.7, USD 1.0.
- Rules from DECISIONS.md "Contract (M0)": money in uses the amount received, money out the amount paid, both converted. A transaction with both sides in the same client's accounts (`t21`, `t26`, `t29`) counts as neither, and its counterparty isn't a new counterparty. `t24` (B pays A) is money out for B and money in for A.

## Client cards

Every client has a description and its expected activity, and no card reads more suspicious than another. None describes anything in the transactions. Expected amounts are per day, in GBP.

| Client | Kind | Accounts | Expected in / out | Formats |
|---|---|---|---|---|
| A | business, bakery | 1 | £100 / £600 | cash, credit card |
| B | individual | 1 | £70 / £50 | ACH, credit card |
| C | business, football club | 2 | £300 / £150 | ACH |
| D | business, travel agent | 1 | £500 / £350 | wire, credit card |
| E | business, driving instructor | 1 | £50 / £20 | credit card, ACH |

## Content checks (scenario lint)

The fixture passes every content check:

- 5 clients, A to E, each with a complete KYC card: a payment format at least, daily amounts of at least 0, and text for its usual counterparties and source of funds.
- 3 decoys (A, C, D), each with a misconception and an explanation; at least 2 are needed.
- No blank text: every client's description and card text, all 41 references, and the names of all 18 public external accounts and the hidden one (`acc_h_u1`).
- Laundering visible before day *k* = 5: `t05` on day 1, `t15`, `t16` (day 2), `t21`, `t22` (day 3), `t29`, `t30` (day 4). Only `t36` is on day 5.
- The trail has one text for each of days 1 to 5; the opening day (2) to the cash-out day (5) are needed. `report_from_day` is 3, one of the days the player can act on (2 to 4).
- E's alerts keep it in play (PRD §4.2). The laundering starts on day 1 (`t05`), and `al_4` ("Alerts") opens that day and is updated on days 2, 3 and 4. So E has an alert on every laundering day before *k*, a new one on the first, and one opened since the start on every day from 1 to 4.
- No dataset IDs: no "#" followed by digits in any string, and no nine-hex-digit word starting `80`. The closest is `acc_x_r2`'s routing number `021000000`, which starts `02`.

## Released transactions

D's school trip, `t38` to `t41`, was added after the rest, so its IDs come last but its transactions fall between the others by time.

| Through day | Transactions | Count |
|---|---|---|
| 1 | t01–t07 | 7 |
| 2 | t01–t18 | 18 |
| 3 | t01–t28, t38, t39 | 30 |
| 4 | t01–t35, t38–t41 | 39 |
| 5 (debrief only) | t01–t41 | 41 |

A new game opens on day 2, so its view holds t01–t18. Same-minute order: `t25` and `t26` are both at 12:00 on day 3, and `t23` and `t38` both at 10:00; the transaction ID breaks the tie. Day 3 runs t19–t23, t38, t24–t26, t39, t27, t28; day 4 runs t29–t32, t40, t33, t41, t34, t35.

## Daily totals (£)

In pounds, the home currency: a euro is £0.88, an Australian dollar £0.56 and a US dollar £0.80. The alert rules below measure the same totals in USD, at $1.25 a pound.

| Client | Day | Money in | Money out | Worked out |
|---|---|---|---|---|
| A | 1 | 100 | 1,000 | in t07 £100; out t01 £1,000 |
| A | 2 | 100 | 1,000 | in t18; out t08 |
| A | 3 | 120 | 1,000 | in t28 £100 + t24 £20; out t19 |
| A | 4 | 100 | 1,000 | in t35; out t31 |
| A | 5 | 0 | 1,000 | out t37 (debrief only) |
| B | 1 | 2,000 | 0 | in t03 £2,000 |
| B | 2 | 0 | 0 | quiet day, still a point (no gaps) |
| B | 3 | 0 | 820 | out t23 £800 + t24 £20 |
| B | 4 | 0 | 0 | |
| B | 5 | 0 | 0 | (debrief only) |
| C | 1 | 0 | 0 | quiet day |
| C | 2 | 2,000 | 0 | in t10–t13, 4 × £500 |
| C | 3 | 0 | 0 | t26 internal (club to ground fund) |
| C | 4 | 0 | 0 | |
| C | 5 | 0 | 0 | (debrief only) |
| D | 1 | 500 | 560 | in t06 £500; out t02 A$1,000 |
| D | 2 | 500 | 560 | in t17; out t09 |
| D | 3 | 8,500 | 7,280 | in t27 £500 + t38 £8,000; out t20 A$1,000 + t39 A$12,000 |
| D | 4 | 8,500 | 7,280 | in t34 £500 + t40 £8,000; out t32 A$1,000 + t41 A$12,000 |
| D | 5 | 0 | 0 | (debrief only) |
| E | 1 | 950 | 0 | in t04 £50 + t05 £900 |
| E | 2 | 1,950 | 0 | in t14 £50 + t15 £1,200 + t16 £700 |
| E | 3 | 50 | 1,760 | in t25 £50; out t22 €2,000; t21 internal |
| E | 4 | 50 | 1,200 | in t33 £50; out t30 $1,500; t29 internal |
| E | 5 | 0 | 1,000 | out t36 £1,000 (debrief only) |

## First appearance of each counterparty, per client

| Client | Counterparty account | First day |
|---|---|---|
| A | acc_x_flour | 1 |
| A | acc_x_cards | 1 |
| A | acc_b1 (client B) | 3 |
| B | acc_x_employer | 1 |
| B | acc_x_landlord | 3 |
| B | acc_a1 (client A) | 3 |
| C | acc_x_b1, acc_x_b2, acc_x_b3, acc_x_b4 | 2 |
| D | acc_x_tours | 1 |
| D | acc_x_holcards | 1 |
| D | acc_x_school | 3 |
| E | acc_x_booking | 1 |
| E | acc_x_s1 | 1 |
| E | acc_x_s2 | 2 |
| E | acc_x_s3 | 2 |
| E | acc_x_r1 | 3 |
| E | acc_x_r2 | 4 |
| E | acc_x_r3 | 5 (debrief only) |

E's own account (`t21`, `t29`) and C's second account (`t26`) are never counterparties.

## External counterparties in the view

| Through day | New external accounts | Total |
|---|---|---|
| 1 | flour, tours, employer, booking, s1, holcards, cards | 7 |
| 2 | b1, b2, b3, b4, s2, s3 | 13 |
| 3 | r1, landlord, school | 16 |
| 4 | r2 | 17 |
| 5 (debrief only) | r3 | 18 |

`acc_x_landlord` is at the player's own bank but isn't a client, so it shows as external. `acc_h_u1` (hidden hop) never appears in a game view.

## Alerts

Rulebook 2 (PRD §3.8, DECISIONS.md "Senior analyst game"). Every rule is measured at the end of each day *d*, in USD, over the same money in and out as "Daily totals", and a move between a client's own accounts (`t21`, `t26`, `t29`) counts as neither. An alert holds every transaction its totals count. An alert stays open while its rule breaches day after day; each breach with a transaction of its own day adds the ones the alert doesn't hold yet. A breach after a day without one opens a new alert, if it has a transaction of its own day. The update's time is its latest transaction's. Alerts are numbered by the day and time they open, then client; a tie keeps rule order.

### Activity above expected profile

A day's money in breaches above 150% of the card's daily money in, and money out above 150% of its money out, each converted at $1.25 a pound. The alert holds the day's payments the way that breached; both ways are measured.

| Client | Card in / out | Breaches above | Days that breach |
|---|---|---|---|
| A | $125 / $750 | $187.50 / $1,125 | out every day: $1,250 (t01, t08, t19, t31, t37). Money in is at most $150 |
| B | $87.50 / $62.50 | $131.25 / $93.75 | day 1 in $2,500 (t03); day 3 out $1,025 (t23 $1,000 + t24 $25). Day 2 is quiet, so day 3 opens a new alert |
| C | $375 / $187.50 | $562.50 / $281.25 | day 2 in $2,500 (t10–t13). Day 3's only payment is internal |
| D | $625 / $437.50 | $937.50 / $656.25 | out on days 1 and 2: $700 (t02, t09). Both ways on days 3 and 4: $10,625 in, $9,100 out |
| E | $62.50 / $25 | $93.75 / $37.50 | in on day 1 ($1,187.50: t04, t05) and day 2 ($2,437.50: t14–t16); out on day 3 ($2,200: t22; in $62.50 isn't over), day 4 ($1,500: t30) and day 5 ($1,250: t36) |

### Round amounts

At least 3 payments over days *d* − 2 to *d* in exact multiples of 1,000 of the currency the client's account sees: received for money in, paid for money out.

- A: £1,000 to the flour mill every day. Day 2 has two (t01, t08); day 3 three (t01, t08, t19), opening the alert; day 4 adds t31 (t08, t19, t31), day 5 t37.
- D: A$1,000 to the tours every day, and on days 3 and 4 £8,000 in and A$12,000 out. Day 3 measures days 1–3: t02, t09, t20, t38, t39, five. Day 4 measures days 2–4: seven, adding t32, t40, t41.
- B: only t03 (£2,000). E: t22 (€2,000) and t36 (£1,000), never 3 within 3 days. C's are £500.

### Change from previous activity

From day 2: a day's money in plus money out at least 3× the daily average of every day before it, and at least $10,000. Only D reaches $10,000 in a day: day 3's $19,725 against ($1,325 + $1,325) / 2 = $1,325 (3× is $3,975) breaches, holding t20, t38, t39, t27; day 4's $19,725 against ($1,325 × 2 + $19,725) / 3 = $7,458.33 (3× is $22,375) doesn't.

### Rapid movement of funds

Money in over days *d* − 1 and *d*, and money out after the window's first money in. It breaches when money in is at least $10,000 and money out at least 80% of it.

| Client | Day | Days measured | Money in | Money out | Share | Breach? |
|---|---|---|---|---|---|---|
| A | 1–4 | | at most 275 | | | no: under $10,000 in |
| B | 1, 3 | | at most 2,500 | | | no |
| C | 2–3 | | at most 2,500 | | | no |
| D | 2 | 1–2 | 1,250 | after t06 (day 1, 17:00): 700 | | no: under $10,000 in |
| D | 3 | 2–3 | 625 + 10,000 + 625 = 11,250 | after t17 (day 2, 17:00), so not t09: 700 + 8,400 = 9,100 | 80.9% | **yes** |
| D | 4 | 3–4 | 10,625 + 10,625 = 21,250 | after t38 (day 3, 10:00), so not t20: 8,400 + 700 + 8,400 = 17,500 | 82.4% | **yes**, an update (day 3 was its last) |
| E | 1–5 | | at most 3,625 | | | no: under $10,000 in |

### Rules that raise nothing

- Funnel in and out need 5 distinct senders or recipients over 3 days: the most any client has is 4 senders (C's sponsors on day 2; E's booking platform and three pupils over days 1–2).
- Same or similar amounts need $10,000 together: A's three £1,000 payments make $3,750, D's three £500 card payments $1,875, and D's two £8,000 and two A$12,000 payments are only two each.
- Foreign activity needs $10,000 of foreign currency in a day: D's most is $9,100 (t20, t39) and E's $2,200 (t22).

### The alerts

| Alert | Client | Rule | Opens | Updates, with the transactions each adds |
|---|---|---|---|---|
| `al_1` | A | profile | day 1, 06:00 | d1 t01 (in $125, out $1,250); d2 t08; d3 t19 (in $150); d4 t31; d5 t37 (in $0) |
| `al_2` | D | profile | day 1, 08:00 | d1 t02 (in $625, out $700); d2 t09; d3 t20, t38, t39, t27 at 17:00 (in $10,625, out $9,100); d4 t32, t40, t41, t34 |
| `al_3` | B | profile | day 1, 09:00 | d1 t03 (in $2,500, out $0) |
| `al_4` | E | profile | day 1, 14:00 | d1 t04, t05 (in $1,187.50); d2 t14, t15, t16 at 16:10 (in $2,437.50); d3 t22 at 09:05 (in $62.50, out $2,200); d4 t30 at 00:40 (out $1,500); d5 t36 at 00:50 (in $0, out $1,250) |
| `al_5` | C | profile | day 2, 11:00 | d2 t10–t13 (in $2,500) |
| `al_6` | A | round amounts | day 3, 06:00 | d3 t01, t08, t19 (3); d4 t31 (3); d5 t37 (3) |
| `al_7` | B | profile | day 3, 11:30 | d3 t23, t24 (in $0, out $1,025) |
| `al_8` | D | round amounts | day 3, 15:00 | d3 t02, t09, t20, t38, t39 (5); d4 t32, t40, t41 at 15:00 (7) |
| `al_9` | D | rapid movement | day 3, 17:00 | d3 t17, t20, t38, t39, t27 (81% of $11,250 within days 2–3); d4 t32, t40, t41, t34 (82% of $21,250 within days 3–4) |
| `al_10` | D | change from previous | day 3, 17:00 | d3 t20, t38, t39, t27 ($19,725 against $1,325) |

`al_9` and `al_10` open at the same minute on the same client: rapid movement comes first in rule order. The profile alerts measure the card's amounts too: A's $125 in and $750 out, B's $87.50 and $62.50, C's $375 and $187.50, D's $625 and $437.50, E's $62.50 and $25.

So the view on day 2 holds `al_1` to `al_5`, one per client; on day 3 `al_6` to `al_10` open, `al_9` with its first update only, and `t09`, out before any money came in, isn't in `al_9`; on day 4 `al_9` is updated. A wrong SAR on D at the end of day 2 clears D, and with it `al_2` and every alert D would have opened.

### The queue

Days 1 to 4, from the alerts above (PRD §3.2). A client joins with a new alert, ordered by when it opened, behind those already waiting, and leaves when every alert they have has stopped or been settled. Every alert here is open only on the days it's updated.

| Turns | Day 1 | Day 2 | Day 3 | Day 4 |
|---|---|---|---|---|
| Everyone kept | A, D, B, E | A, D, E, C (`al_3` stopped; `al_5` is new) | A, D, E, B (`al_5` stopped; `al_7` is new) | A, D, E (`al_7` and `al_10` stopped) |
| A closed or reported on day 1 | A, D, B, E | D, E, C (`al_1`'s update is quiet) | D, E, A, B (`al_6` 06:00, `al_7` 11:30) | D, E, A (`al_6` only) |
| D closed on day 2 | A, D, B, E | A, D, E, C | A, E, B, D (`al_7` 11:30, `al_8` 15:00) | A, E, D (`al_8`, `al_9`) |
| Everyone closed the day they come up, but E on day 1 too | A, D, B, E | C | A, B, D | nobody |

### Singled out

Each update singles out the transactions its rule is about (PRD §3.8). For the two round amounts alerts that's every one an update adds: `al_6` d3 t01, t08, t19, d4 t31, d5 t37; `al_8` d3 t02, t09, t20, t38, t39, d4 t32, t40, t41. Every other alert here measures the client's whole day, so it singles out none. No funnel fires on the fixture; one on D on day 3 would single out t38, its only payment with a counterparty first seen after day 1 (`acc_x_school`, day 3).

So on day 3, D's page has the tour operator and the school in red, not the card company.

## The state machine on the fixture

Each day ends with one batch of decisions: a close or a SAR on any open client, each with a reason; a client left out stays on EDD. The rows of DESIGN.md §6.1 are tried in order: a close on E, a SAR on E, a second SAR on an innocent client, the end of day 4, otherwise the next day.

| Path | Result |
|---|---|
| A new game | Playing day 2 (Friday), version 0, 2 SARs left, A to E open, nothing resolved, no banner |
| SAR on E at the end of day 2, 3 or 4 | Ended: caught, last day = the filing day; E stays open, nothing resolved |
| SAR on E at the end of day 4 | Caught on the last day of play: the cash-out was due out at 00:50 on day 5 |
| SAR on E with a close on A, end of day 2 | Ended: caught on day 2; A resolved (closed, day 2) |
| Close on E at the end of day 3 | Playing day 4 (Sunday), 2 SARs left, A to D open, E resolved (day 3), no banner: a close says nothing |
| Close on E at the end of day 2, then EDD on days 3 and 4 | Ended: closed the launderer, last day 4 (not money gone) |
| Close on E with a SAR on C at the end of day 2 | Playing day 3, banner "C innocent", 1 SAR left, A, B, D open |
| …then a SAR on A at the end of day 3 | Ended: closed the launderer (not out of SARs), last day 3 |
| Close on E at the end of day 2, then give up | Ended: gave up, last day 3 |
| Close A, B, D, E with a SAR on C at the end of day 2 | Ended: closed the launderer on day 2: no client is left open |
| Close on B at the end of day 2 | Playing day 3, 2 SARs left, A, C, D, E open, B resolved (closed, day 2), no banner |
| SAR on C at the end of day 2 | Playing day 3, banner "C innocent", 1 SAR left, A, B, D, E open, C resolved (cleared, day 2) |
| …then a SAR on A at the end of day 3 | Ended: out of SARs (two wrong SARs), last day 3 |
| …then a SAR on A at the end of day 4 (End day 3 first) | Ended: out of SARs, last day 4 (not money gone) |
| …then a SAR on E at the end of day 3 | Ended: caught, last day 3 |
| …then End day 3 and End day 4 | Ended: money gone, last day 4 |
| First SAR wrong at the end of day 4 | Ended: money gone, last day 4 (no extra day) |
| End day 2, 3 and 4 with every client on EDD | Ended: money gone, last day 4 |
| Give up on any day | Ended: gave up, last day = that day |
| A batch with a decision on "Z", on a closed or cleared client, two for one client, two SARs, a reason of only spaces, or closes on every open client (A to E on day 2); or any action after the end | Rejected (`422`), nothing stored, even a decision in it that would catch E |

### What a resolved client takes out of the view

A closed or cleared client leaves the clients, and its transactions, daily totals and first appearances leave the view. A transaction with a side in an open client stays; the resolved client's account in it becomes a counterparty, under the client's name.

| After | Transactions through day 3 | Counterparties |
|---|---|---|
| SAR on C, day 2 | t01–t28 and D's t38, t39, less C's t10–t13 and t26: 25 | 16 less b1–b4: 12 |
| Close on B, day 2 | t01–t28 and D's t38, t39, less B's t03 and t23; t24 (B pays A) stays: 28 | 16 less employer and landlord, plus `acc_b1` as "Robin Testwell": 15 |

Versions: a new game is version 0 on day 2, and each applied action adds 1. So day *d* is version *d* − 2 while playing, and a game that ended on day *d* is version *d* − 1.

## Scoring: PRD §3.6's worked example

Let D = *k* − 1 = 4, the last day the player can act, and N = 3, the days they can decide on from the opening day (2, 3 and 4). A decision on day *d* has r = D − d + 1 days left: 3 on day 2, 2 on day 3, 1 on day 4. The launderer's reason earns 2N × p on any day. The most a game can earn, max = 10N = 30.

| Bracket | Points |
|---|---|
| 1st attempt, day 2 | 500–599 |
| 1st attempt, day 3 | 400–499 |
| 1st attempt, day 4 | 300–399 |
| 2nd attempt, day 3 | 200–299 |
| 2nd attempt, day 4 | 100–199 |
| Not caught | 0–99 |

The game:

| Day | Decision | Credit p | Earns | Worked out |
|---|---|---|---|---|
| 2 | close B (innocent) | 1 | 6 | N + r × (1 + p) ÷ 2 = 3 + 3 × 2 ÷ 2 |
| 3 | close C (innocent), Jev's 0.45 | 0.5 | 4.5 | 3 + 2 × 1.5 ÷ 2 |
| 3 | SAR on D (innocent): one SAR used | | 0 | |
| 4 | SAR on E (the launderer): caught, 2nd attempt, day 4 | 1 | 6 | 2N × p = 6 × 1 |
| end | A still open | | 3 | N, half points |

Earned = 6 + 4.5 + 0 + 6 + 3 = 19.5 of 30. Bracket "2nd attempt, day 4", floor 100. Score = 100 + ⌊99 × 19.5 ÷ 30⌋ = 100 + ⌊1,930.5 ÷ 30⌋ = 100 + ⌊64.35⌋ = **164**.

A credit is Jev's probability rounded to a band: below 0.3 → 0, 0.3 to below 0.7 → 0.5, 0.7 and up → 1.

One game in each bracket, every credit 1 unless given. An innocent client still open earns N = 3; a SAR on an innocent client 0; the launderer closed or never reported 0.

| Game | Bracket | Earned | Score |
|---|---|---|---|
| Day 2: close A, B, C, D and a SAR on E | 1st attempt, day 2 | 4 × (3 + 3 × 2 ÷ 2) + 6 = 30 | 500 + ⌊99 × 30 ÷ 30⌋ = **599**, the top |
| Day 2: a SAR on E, nothing else | 1st attempt, day 2 | 4 × 3 + 6 = 18 | 500 + ⌊59.4⌋ = **559** |
| Day 3: a SAR on E | 1st attempt, day 3 | 18 | 400 + ⌊59.4⌋ = **459** |
| Day 4: a SAR on E | 1st attempt, day 4 | 18 | 300 + ⌊59.4⌋ = **359** |
| Day 2: a SAR on C; day 3: a SAR on E | 2nd attempt, day 3 | 3 × 3 + 6 = 15 | 200 + ⌊49.5⌋ = **249** |
| Day 2: a SAR on C; day 4: a SAR on E, its reason p = 0 | 2nd attempt, day 4 | 3 × 3 + 0 = 9 | 100 + ⌊29.7⌋ = **129** |
| The worked example with C's p = 1 | 2nd attempt, day 4 | 6 + 5 + 0 + 6 + 3 = 20 | 100 + ⌊66.0⌋ = **166** |
| Day 2: give up | Not caught | 4 × 3 = 12 | ⌊39.6⌋ = **39** |
| Day 2: close E, then days on EDD to day 4 | Not caught | 12 | **39** |
| Day 2: a SAR on C; day 3: a SAR on A | Not caught | 2 × 3 = 6 | ⌊19.8⌋ = **19** |
| Day 4: close A and B, then the money's gone | Not caught | 2 × (3 + 1 × 2 ÷ 2) + 2 × 3 = 14 | ⌊46.2⌋ = **46** |
| *k* = 6 (the cash-out a day later, N = 4, max 40): day 2, a SAR on E | 1st attempt, day 2 of 8 brackets, floor 700 | 4 × 4 + 8 = 24 | 700 + ⌊59.4⌋ = **759** |

## Guided practice

`guide.json` is a guide for the fixture, kept beside it so `v1.json` stays an ordinary case; tests put it in as `answer.guide`. Its reasons are `short_right` samples of A, C and E.

| Day | Steps | Decisions |
|---|---|---|
| 2 | 7 | close A |
| 3 | 4 | close C, a SAR on E: caught |

Every credit is 1. A earns 3 + 3 × 2 ÷ 2 = 6, C 3 + 2 × 2 ÷ 2 = 5, E 2 × 3 × 1 = 6, and B and D stay open for 3 each: 23 of 30. Bracket "1st attempt, day 3", floor 400: 400 + ⌊99 × 23 ÷ 30⌋ = 400 + ⌊75.9⌋ = **475**.

## Opening later

A game opens on the first laundering day, or day 2 if that's later. The fixture's laundering is `t05` (day 1), `t15`, `t16` (day 2), `t21`, `t22` (day 3), `t29`, `t30` (day 4) and `t36` (day 5 = *k*), so it opens on day 2. With only some of them labelled laundering:

| Laundering | Opens on | Days to decide on |
|---|---|---|
| `t15`, `t36` | 2 | 2, 3, 4 |
| `t21`, `t22`, `t29`, `t30`, `t36` | 3 | 3, 4 |
| `t29`, `t30`, `t36` | 4 | 4 |
| `t36` | 5 | none: lint refuses it |

Opening on day 3: the first view holds t01–t28, `t38` and `t39` at version 0, End day makes it day 4 at version 1, and End day again ends it (money gone, last day 4) at version 2. N = 2 and max = 20.

| Bracket | Points |
|---|---|
| 1st attempt, day 3 | 300–399 |
| 1st attempt, day 4 | 200–299 |
| 2nd attempt, day 4 | 100–199 |
| Not caught | 0–99 |

Day 3: close A and a SAR on E, every credit 1. A earns 2 + 2 × 2 ÷ 2 = 4, B, C and D stay open for 2 each, E earns 2 × 2 × 1 = 4: 14 of 20. 300 + ⌊99 × 14 ÷ 20⌋ = 300 + ⌊69.3⌋ = **369**.

## The debrief's trail

The answer key's first day with enough evidence is day 3: three strangers have paid in once (`t05`, `t15`, `t16`) and the money goes out abroad (`t22`). E's only alert, `al_4`, opens on day 1, so day 1 is the only one with a new alert, "more than its card expects".

| Game | Days with the player | What day 3 says | Heading of the days after |
|---|---|---|---|
| E reported on day 2 | 1–2 | By now there was enough evidence to report it. | If you hadn't reported Fixture School of Motoring |
| E reported on day 3 | 1–3 | This was the day to report it. | the same |
| E reported on day 4 | 1–4 | You could have reported it here. | the same |
| E closed on day 2, whatever follows | 1–2 | You could have reported it here. | After you closed Fixture School of Motoring |
| Gave up on day 3 | 1–3 | You could have reported it here. | After you gave up |
| SARs on C (day 2) and A (day 3) | 1–3 | You could have reported it here. | After your last report |
| No decision | 1–4 | You could have reported it here. | After your last day |

Day 1 always says the player hadn't taken over yet. Moves on A to D never show in the trail, only under the other four.

## Leak markers

Every hidden text in the fixture carries a `[leak:…]` marker: the typology text, the launderer's `why`, the trail's days, the decoy explanations, each client's reason criteria (its first criterion, first misconception, model answer and first right sample), the hidden account's name and its bank's name, and the reference of `t36`. The leak test checks:

- No response but the debrief contains `[leak:`. While the game is playing, none contains the launderer's role, `cash_out`, or the ID of a transaction, account or alert first seen after the current day (on day *d*: any `t` with day > *d*; `acc_x_r2` before day 4; `acc_x_r3`; `acc_h_u1`; `al_6` to `al_10` before day 3). On day 3, `al_9` shows none of its day-4 update.
- Only a game that ended on the launderer (caught, or closed them) may say "launderer"; any other ending may say it in its own verdict's words only.

## Reason grading

Each client has one sample reason of each kind, so the check sends 25 requests: A's five, then B's, to E's, each in the order right, short right, misconception, vague, wrong. A to D are sent as closes and E as a SAR, its right decision. The right samples are the long ones carrying `[leak:samples-…]`, and the short right ones are the five-to-nine-word lines of `short_right`. Every other sample states a misconception, says nothing ("looks fine") or gets the facts wrong (A "only ever receives card payments"; E "pays the same supplier in cash").

## Heuristic baselines

`scenario-baselines` ranks the clients on each SAR day (days 2, 3 and 4), using days 1 to *d* (DECISIONS.md, A5). A client's transactions are those on its tab: either side in one of its accounts, each counted once, so `t21`, `t29` and `t26` count once for E and C, and `t24` counts for both A and B. Volume and cash are the USD value of the amount paid (so `t21` is £1,800 = $2,250, not €2,000). A counterparty is the other account, when it isn't the client's own, so `t21`, `t26` and `t29` have none. Foreign means a currency other than GBP on either side. One-off counts the client's transactions with a counterparty whose (counterparty, amount paid to the cent) pair appears in no other of its transactions, the spike's `oneoff_txn`. On the fixture every repeated counterparty repeats its amount too, so the count equals the number of counterparties seen once, except for D from day 3: the tour operator is paid A$1,000 and A$12,000. With `t18` changed to £120, A has 2 one-offs on day 2 (`t07`, `t18`) and 2 on day 3 (`t18`, `t24`).

| Client | Day | Volume | Cash | Counterparties | Foreign | One-off | Worked out |
|---|---|---|---|---|---|---|---|
| A | 2 | 2,750 | 2,500 | 2 | 0 | 0 | t01, t08 £1,000 cash; t07, t18 £100; flour and cards twice each |
| A | 3 | 4,150 | 3,750 | 3 | 0 | 1 | + t19 £1,000 cash, t28 £100, t24 £20; acc_b1 once |
| A | 4 | 5,525 | 5,000 | 3 | 0 | 1 | + t31 £1,000 cash, t35 £100 |
| B | 2 | 2,500 | 0 | 1 | 0 | 1 | t03 £2,000 |
| B | 3 | 3,525 | 0 | 3 | 0 | 3 | + t23 £800, t24 £20; employer, landlord, acc_a1 once each |
| B | 4 | 3,525 | 0 | 3 | 0 | 3 | nothing on day 4 |
| C | 2 | 2,500 | 0 | 4 | 0 | 4 | t10–t13 £500 each, b1–b4 once each |
| C | 3 | 3,750 | 0 | 4 | 0 | 4 | + t26 £1,000 (internal, no counterparty) |
| C | 4 | 3,750 | 0 | 4 | 0 | 4 | nothing on day 4 |
| D | 2 | 2,650 | 0 | 2 | 2 | 0 | t02, t09 A$1,000; t06, t17 £500 |
| D | 3 | 22,375 | 0 | 3 | 4 | 2 | + t20 A$1,000, t27 £500, t38 £8,000, t39 A$12,000 ($8,400); school once; (school, £8,000) and (tours, A$12,000) once each |
| D | 4 | 42,100 | 0 | 3 | 6 | 0 | + t32 A$1,000, t34 £500, t40 £8,000, t41 A$12,000; both trip amounts now repeat |
| E | 2 | 3,625 | 0 | 4 | 0 | 3 | t04, t14 £50, t05 £900, t15 £1,200, t16 £700; s1–s3 once, booking twice |
| E | 3 | 8,137.5 | 0 | 5 | 2 | 4 | + t21 £1,800, t22 €2,000, t25 £50; r1 once; t21 and t22 in EUR |
| E | 4 | 11,200 | 0 | 6 | 4 | 5 | + t29 £1,200, t30 $1,500, t33 £50; r2 once; t29 and t30 in USD |

Who each baseline picks (every client tied at the top):

| Baseline | Day 2 | Day 3 | Day 4 |
|---|---|---|---|
| Highest volume | E | D | D |
| Most cash | A | A | A |
| Most unique counterparties | C, E | E | E |
| Most foreign currency | D | D | D |
| Most one-off counterparties | C | C, E | E |
| Most alerts | A, B, C, D, E | D | D |

Most alerts counts the alerts each client has opened by the day, not their updates ("Alerts"): one each on day 2; on day 3 A 2, B 2, C 1, D 4, E 1, and the same on day 4.

With E as the launderer the fixture fails six times: highest volume on day 2, most unique counterparties on all three days (tied with C on day 2), and most one-off counterparties on days 3 (tied with C) and 4. Most alerts also picks E on day 2, tied with everyone, but it's only reported, never a failure: every client is at the top for alerts on day 2, so whoever the launderer is, it's picked there. With D as the launderer, most alerts picks D on all three days. B is at the top nowhere else, so the fixture with B as launderer passes. A is at the top for cash on every day and nowhere else.
