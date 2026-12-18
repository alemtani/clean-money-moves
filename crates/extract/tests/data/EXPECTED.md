# Synthetic HI-Small: expected values, worked out by hand

`crates/extract`'s tests assert against these values. The three data files here are made up and written by hand in HI-Small's formats (spike/FINDINGS.md §1); no row comes from the real dataset. `config.toml` is a made-up config for them. The values below are worked out by hand from the files, never by running the code under test (DECISIONS.md, Verification). If a file changes, redo this one by hand first.

Rows are numbered from 0 in `HI-Small_Trans.csv`, not counting the header, as the spike's `txn_id` does. Patterns are numbered from 0 by their `BEGIN` lines.

## Cast

The scenario's bank is `10`. The transactions file pads bank IDs (`010`, `0220`, `007`, `099`); the accounts file doesn't; one line of the patterns file writes `00010`. All of them are the same bank once leading zeros go.

| Client | Entity | Accounts at bank 10 | Notes |
|---|---|---|---|
| A | `20000000A` | `10000000A` | |
| B | `20000000B` | `10000000B`, `1000000B2` | two accounts; row 3 moves money between them |
| C | `20000000C` | `10000000C` | the launderer: the only client in pattern 1 |
| D | `20000000D` | `10000000D` | also holds `1000000D2` at bank 220, which isn't a client account |
| E | `20000000E` | `10000000E` | |

Others: `100000010` (entity `200000010`) and `10000000F` (entity `20000000F`, which the accounts file lists but the config doesn't cast) are non-client accounts at bank 10. Banks 220, 3301, 7 and 99 hold the other external accounts.

## Days

The first row (row 0) is on 2022/02/28, but row 1 is on 2022/02/27, the earliest date in the file. So day 1 is 2022/02/27, a **Sunday**. 2022 isn't a leap year, so the days run across the month end:

| Date | 02/27 | 02/28 | 03/01 | 03/02 | 03/03 | 03/04 | 03/09 | 03/10 |
|---|---|---|---|---|---|---|---|---|
| Day | 1 | 2 | 3 | 4 | 5 | 6 | 11 | 12 |

## Pattern 1 (`GATHER-SCATTER`), the config's pick

Its nine lines match rows 7, 10, 13, 14, 17, 18, 19, 23 and 24. Line 8 of the file (row 10) writes the bank as `00010` and the amounts as `1000.0`, and still matches.

| Row | Day | Time | From → to | Client? |
|---|---|---|---|---|
| 7 | 2 | 10:30 | `100000040` (7) → `100000020` (220) | none: hidden |
| 10 | 3 | 09:00 | `100000020` → C | C |
| 13 | 4 | 08:30 | `100000021` → C | C |
| 14 | 4 | 10:00 | `100000030` → C | C |
| 17 | 5 | 14:30 | C → `100000040` | C |
| 18 | 5 | 14:30 | C → `100000021` | C |
| 19 | 5 | 09:00 | C → `100000031` | C |
| 23 | 4 | 09:00 | `100000031` (3301) → `100000010` (10, not a client) | none: hidden |
| 24 | 12 | 12:00 | `100000040` (7) → `100000099` (99) | none: after *k*, left out |

- **Launderer:** C, the only client with an account in the pattern.
- **Typology:** gather-scatter.
- ***k* = 5**, the day of C's last pattern row (rows 17–19).
- **Cash-out: row 18.** On day 5, rows 17 and 18 are both at 14:30 (minute 870), later than row 19 at 09:00 (minute 540), which comes later in the file. Of the tie, row 18 is the later row.
- **Hidden hops:** rows 7 and 23, in that order. Row 23 lands on a bank-10 account, but not a client's. Row 24 has no client either, but it's on day 12, after *k*, so it's left out: hidden hops run on days 1 to *k*, like the visible rows.

## Visible transactions, days 1 to 5

Every row with a client's bank-10 account on either side, on days 1 to 5, in row order: **16 rows**.

| Row | Day | Minute | Client side | Laundering |
|---|---|---|---|---|
| 0 | 2 | 480 | A pays | 0 |
| 1 | 1 | 555 | A pays | 0 |
| 3 | 1 | 690 | B to B (own accounts) | 0 |
| 4 | 1 | 720 | E pays (USD paid, EUR received) | 0 |
| 8 | 2 | 840 | C receives cash from bank 99 | **1** (not in the pattern) |
| 10 | 3 | 540 | C receives | **1** |
| 11 | 3 | 660 | A receives from `10000000F` | 0 |
| 13 | 4 | 510 | C receives | **1** |
| 14 | 4 | 600 | C receives (GBP) | **1** |
| 15 | 4 | 960 | C pays B | 0 |
| 17 | 5 | 870 | C pays | **1** |
| 18 | 5 | 870 | C pays | **1** |
| 19 | 5 | 540 | C pays | **1** |
| 21 | 5 | 1439 | D pays (23:59, still day 5) | 0 |
| 29 | 1 | 960 | B receives (GBP) | 0 |
| 30 | 2 | 660 | D pays (GBP) | 0 |

Seven are labelled laundering: rows 8, 10, 13, 14, 17, 18, 19. Row 8 is labelled but in no pattern; the label comes from the `Is Laundering` column, not from the pattern.

Not visible: row 5 (D's account at bank 220, not at bank 10), row 22 (A, but day 6, after *k*), row 23 (pattern hop to a non-client at bank 10), rows 2, 6, 9, 12, 16, 20, 25–28 (no client account).

## Banks

Banks in the visible rows and hidden hops, with the accounts file's names:

| Bank | Name |
|---|---|
| 10 | UK Bank #10 |
| 220 | Germany Bank #220 |
| 3301 | Japan Bank #3301 |
| 7 | Savings Bank of Nowhere |
| 99 | Crytpo Bank #99 |

The names follow HI-Small's two forms: "*Country* Bank #N", with the dataset's own misspelling "Crytpo" for crypto banks, and US-style names with no number.

## USD rates

As the spike works them out (`spike/aml_data.py`, `usd_rates`): for each currency X, the median of received ÷ paid over the rows paid in USD and received in X, across the whole file; that's units of X per USD, and the scenario wants USD per unit, so 1 ÷ median. USD is 1.

| Currency | Rows (paid USD) | Received ÷ paid | Median | USD per unit |
|---|---|---|---|---|
| GBP | 2, 9, 11 | 80/100 = 0.8, 150/200 = 0.75, 41/50 = 0.82 | 0.8 | **1.25** |
| EUR | 4, 6 | 50/100 = 0.5, 30/100 = 0.3 | (0.5 + 0.3) / 2 = 0.4 | **2.5** |
| USD | | | | **1** |

- Row 12 (paid GBP, received USD) and row 16 (paid GBP, received EUR) aren't paid in USD, so they don't count. Counting row 16 would make EUR's median 0.5 and its rate 2.
- The even count for EUR takes the mean of the middle two ratios. Averaging the inverted ratios instead (2 and 3.33…) would give 2.67, not 2.5.
- Row 20 gives CHF a rate (0.92 per USD), but no visible row or hidden hop uses CHF, so CHF isn't in the selection's rates.
- Rows 2, 6, 9 don't touch a client: rates come from the whole file. Rows 29 and 30 are paid in GBP, so they don't count either.

## Disguise

The disguise covers the 16 visible rows and the 2 hidden hops: rows 0, 1, 3, 4, 7, 8, 10, 11, 13, 14, 15, 17, 18, 19, 21, 23, 29 and 30 each get a transaction ID.

Transaction IDs are handed out in the dataset's time order, (day, minute, row), so sorted by ID the rows run:

| Day | 1 | | | | 2 | | | | 3 | | 4 | | | | 5 | | | |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Row | 1 | 3 | 4 | 29 | 0 | 7 | 30 | 8 | 10 | 11 | 13 | 23 | 14 | 15 | 19 | 17 | 18 | 21 |
| Minute | 555 | 690 | 720 | 960 | 480 | 630 | 660 | 840 | 540 | 660 | 510 | 540 | 600 | 960 | 540 | 870 | 870 | 1439 |

Rows 17 and 18 tie at minute 870; the earlier row comes first.

**Accounts** (14), from the visible rows and the hops: the six client accounts at bank 10 (`10000000A`, `10000000B`, `1000000B2`, `10000000C`, `10000000D`, `10000000E`), the non-clients `10000000F` (row 11) and `100000010` (row 23, a hop) at bank 10, `100000020` and `100000021` at 220, `100000030` and `100000031` at 3301, `100000040` at 7 and `100000099` at 99. D's `1000000D2` at bank 220 is in no selected row, so it gets none.

**Banks** (5): 10, 220, 3301, 7 and 99, as in "Banks" above.

### Bank names and account numbers

Each bank's country comes from its dataset name:

| Bank | Dataset name | Country | Accounts | Number style |
|---|---|---|---|---|
| 10 | UK Bank #10 | United Kingdom | 8: the six client accounts, `10000000F` and `100000010` | sort code and account number, `12-34-56 12345678`; all eight share one sort code |
| 220 | Germany Bank #220 | Germany | 2: `100000020`, `100000021` | IBAN, `DE` and 20 digits, printed in groups of four; both share the 8-digit bank code after the check digits |
| 3301 | Japan Bank #3301 | Japan | 2: `100000030`, `100000031` | bank and branch, then account, `1234-567 1234567`; both share the bank and branch |
| 7 | Savings Bank of Nowhere | United States (no "Bank #N") | 1: `100000040` | routing and account number, `ABA 123456789 1234567890` |
| 99 | Crytpo Bank #99 | Crypto | 1: `100000099` | a wallet address, `bc1q` and 38 bech32 characters |

With bank-name content where each country's list has exactly one name, every name is fixed by hand. The scenario's own bank takes the name given for it, even though the UK list has a name of its own, which stays unused:

| Content | Bank | Name |
|---|---|---|
| ours: "Ashgrove Bank" | 10 | Ashgrove Bank |
| United Kingdom: "Kestrel Bank" | (none: 10 is ours) | |
| Germany: "Rheinwald Bank" | 220 | Rheinwald Bank |
| Japan: "Sakuragi Bank" | 3301 | Sakuragi Bank |
| United States: "Prairie Savings" | 7 | Prairie Savings |
| Crypto: "Coinvault" | 99 | Coinvault |


## Stub

The stub lists what still needs authored text: a name for every counterparty and a reference for every visible transaction.

**Counterparties** (8) are the accounts in the visible rows and hidden hops that aren't a client's account at bank 10, so the same as the disguise's accounts less the six client accounts. Each comes with every row it's in, visible or hidden, in row order:

| Counterparty | Rows |
|---|---|
| `10000000F` at 10 | 11 |
| `100000010` at 10 | 23 (hop) |
| `100000020` at 220 | 0, 1, 7 (hop), 10, 21, 30 |
| `100000021` at 220 | 13, 18, 29 |
| `100000030` at 3301 | 4, 14 |
| `100000031` at 3301 | 19, 23 (hop) |
| `100000040` at 7 | 7 (hop), 17 |
| `100000099` at 99 | 8 |

They're listed bank by bank, banks in text order of their IDs (10, 220, 3301, 7, 99), accounts in text order within a bank. Rows 3 and 15 are between clients (B to B, C to B), so they name no counterparty. D's `1000000D2` is in no selected row.

**References** (16): the visible rows, 0, 1, 3, 4, 8, 10, 11, 13, 14, 15, 17, 18, 19, 21, 29 and 30. Hidden hops get none: a hop has no reference in the scenario file.

Each row is described as day, time, from → to (a client by its letter, anyone else as bank/account), the amount paid and, when it differs, the amount received, and the format:

| Row | Description |
|---|---|
| 4 | day 1 12:00: E → 3301/100000030, 100.00 USD → 50.00 EUR, Wire |
| 11 | day 3 11:00: 10/10000000F → A, 50.00 USD → 41.00 GBP, Ach |
| 14 | day 4 10:00: 3301/100000030 → C, 800.00 GBP, Ach (paid and received the same) |
| 23 | day 4 09:00: 3301/100000031 → 10/100000010, 580.00 USD, Ach (a hop) |

With content that already names `100000020` at 220 and both 3301 accounts, gives `100000021` at 220 only spaces and `100000010` an empty name, and references rows 0 and 1 but leaves rows 3 and 17 blank, the stub still lists 5 counterparties (`10000000F`, `100000010`, `100000021`, `100000040`, `100000099`) and 14 references (every visible row but 0 and 1). Blank text counts as missing, so the stub's own empty entries are listed again.

## Join

`content.toml` here is made-up authored content for this dataset: one entry for each of the 8 counterparties and 16 references in "Stub", the five clients A to E, each with its KYC card's expected activity, and the bank names of "Bank names and account numbers". The join puts it together with the selection and its disguise (seed 42). Opaque IDs, account numbers and warped minutes come from the disguise, so the values below are given in dataset terms and mapped through it.

**Case:** title "Five on Synthetic Street"; the bank is bank 10's ID, in the **United Kingdom**, so the home currency is **GBP**; day 1 is a **Sunday** ("Days"). Rules: 2 SARs. `id` `synthetic`, version 1, from the content; format version 5, rulebook version 2.

**Banks** (5), each with its country and name as in "Bank names and account numbers": Ashgrove Bank (10, United Kingdom), Rheinwald Bank (220, Germany), Sakuragi Bank (3301, Japan), Prairie Savings (7, United States), Coinvault (99, Crypto). Every bank is listed, the bank of a hidden account included.

**Public accounts** (13) are those in the visible rows plus every client account:

| Account | Bank | Holder |
|---|---|---|
| `10000000A` | 10 | client A |
| `10000000B`, `1000000B2` | 10 | client B |
| `10000000C` to `10000000E` | 10 | clients C to E |
| `10000000F` | 10 | Fenwick Bakery (row 11) |
| `100000020` | 220 | Rheinwald Paper (rows 0, 1, 10, 21, 30) |
| `100000021` | 220 | Hafen Logistik (rows 13, 18, 29) |
| `100000030` | 3301 | Sakura Tea Co (rows 4, 14) |
| `100000031` | 3301 | Minato Trading (row 19) |
| `100000040` | 7 | Nowhere Freight (row 17) |
| `100000099` | 99 | Coinvault Wallet (row 8) |

**Hidden accounts** (1): `100000010` at bank 10, Ledgerline Ltd. It's only in row 23, a hop, so it's hidden even though it's at our bank. `100000020` and `100000040` are in a hop too (row 7), but also in visible rows, so they're public.

**Transactions** (16): the visible rows, each with its content reference, in ID order, which is the "Disguise" table's order without the hops: rows 1, 3, 4, 29, 0, 30, 8, 10, 11, 13, 14, 15, 19, 17, 18, 21. Minutes are the dataset minutes through the warp; days stay as they are.

**Answer key:** launderer C; cash-out day 5, cash-out transaction row 18; laundering transactions rows 8, 10, 13, 14, 17, 18 and 19, the visible labelled rows (the labelled hops 7 and 23 have no transaction ID in `transactions`, so they aren't listed); typology gather-scatter. Hidden hops in row order, each with its warped minute:

| Row | Day | Minute (dataset) | From → to | Paid |
|---|---|---|---|---|
| 7 | 2 | 630 | `100000040` (7) → `100000020` (220) | 900.00 USD, ACH |
| 23 | 4 | 540 | `100000031` (3301) → `100000010` (10) | 580.00 USD, ACH |

Row 24, a hop on day 12, is after *k* = 5 and isn't selected ("Pattern 1").

**USD rates:** EUR 2.5, GBP 1.25, USD 1, as in "USD rates".

### Alerts

The join runs rulebook 2 on the visible rows. Each card is in GBP, so at $1.25 a pound it expects, a day:

| Client | In | Out | Breaches above (150%) |
|---|---|---|---|
| A | £20 = $25 | £10 = $12.50 | $37.50 / $18.75 |
| B | £300 = $375 | £100 = $125 | $562.50 / $187.50 |
| C | £200 = $250 | £150 = $187.50 | $375 / $281.25 |
| D | £400 = $500 | £50 = $62.50 | $750 / $93.75 |
| E | £500 = $625 | £50 = $62.50 | $937.50 / $93.75 |

Activity above expected profile, day by day (row 3 is between B's own accounts and counts as neither):

| Client | Day 1 | Day 2 | Day 3 | Day 4 | Day 5 |
|---|---|---|---|---|---|
| A | row 1, £120 = $150 out: breach | row 0, £120 = $150 out: breach | row 11, £41 = $51.25 in: breach | | |
| B | row 29, £500 = $625 in: breach | | | row 15, $60 in: no | |
| C | | row 8, $3,000 in: breach | row 10, $1,000 in: breach | rows 13, 14, $2,100 in: breach (row 15, $60 out, is under) | rows 19, 17, 18, $1,950 out: breach |
| D | | row 30, £100 = $125 out: breach | | | row 21, $40 out: no |
| E | row 4, $100 out: breach | | | | |

Each breach on the day after an alert's last update updates it, so A's and C's alerts run on. Numbered by when they open:

| Alert | Client | Opened | Updates (day: rows) |
|---|---|---|---|
| al_1 | A | day 1, 09:15 | 1: row 1; 2: row 0; 3: row 11 |
| al_2 | E | day 1, 12:00 | 1: row 4 |
| al_3 | B | day 1, 16:00 | 1: row 29 |
| al_4 | D | day 2, 11:00 | 2: row 30 |
| al_5 | C | day 2, 14:00 | 2: row 8; 3: row 10; 4: rows 13, 14; 5: rows 19, 17, 18 |

Every client has an alert by day 2, as lint asks. Rows 29 and 30 are there for that: without them, B and D move no money outside their own accounts by day 2. No other rule fires: no client takes $10,000 over two days (rapid movement), turns over $10,000 in a day (change from previous activity), makes 3 payments in exact thousands within 3 days (only C's rows 8 and 10 are) or 3 of similar size, or deals with 5 counterparties one way in 3 days. The test `the_join_stores_the_alerts_the_rulebook_raises` scales C's rows 14 and 17 up past $10,000 to raise rapid movement too.

### The join's refusals

Each is `content.toml` with one change; the join lists every missing entry and every entry that matches nothing, each list in order (clients, then counterparties, then references):

| Change | Missing | Matches nothing |
|---|---|---|
| client E removed | client E | |
| a client G added | | client G |
| `100000010` removed from `[counterparties.10]` | counterparty 10/`100000010` (hop only) | |
| `1000000D2` named at 220 (row 5, not selected) | | counterparty 220/`1000000D2` |
| `10000000A` named at 10 (a client account) | | counterparty 10/`10000000A` |
| `[counterparties.7]` written `[counterparties.007]` | counterparty 7/`100000040` | counterparty 007/`100000040` |
| reference for row 21 removed | reference for row 21 | |
| references for rows 7 (a hop) and 22 (after *k*) added | | references for rows 7 and 22 |
| client B, `[counterparties.99]` and row 3's reference removed, row 7's added | client B, counterparty 99/`100000099`, reference for row 3 | reference for row 7 |

Blank text isn't refused here: an empty reference or a blank name is kept, for lint to refuse.

## Other configs

Each is `config.toml` with one change:

| Change | Result |
|---|---|
| `bank = "0010"` | the same selection: leading zeros don't matter |
| `pattern = 0` (`FAN-IN`, rows 25 and 26, both C on day 12) | refused: cash-out on day 12, after day 10 |
| `pattern = 2` (`CYCLE`, rows 27 and 28, no client; its `BEGIN` line has no `:` detail) | refused: no client in pattern 2 |
| `pattern = 3` | refused: there's no pattern 3 |
| `E = "200000010"` (the non-client at bank 10) | refused: C and E both in the pattern (row 23 reaches `100000010`) |
| `E = "20000000A"` | refused: entity `20000000A` given twice |
| `E = "200000020"` (an entity at bank 220 only) | refused: E has no account at bank 10 |

## Edited data

| Change | Result |
|---|---|
| Row 22's label set to 1 (A, day 6, outside the window) | refused: A is innocent but has a laundering row |
| Row 5's label set to 1 (D's account at bank 220) | refused: D is innocent but has a laundering row; innocence is per entity, at any bank (spike: `labeled_entities`) |
| Row 21's currencies set to `Yen` | refused: no USD rate for JPY (no row pays USD and receives yen) |
| Pattern 1's line for row 14 with amount `801.00` | refused: patterns file line 10 matches no transaction |
| The accounts file's line for `100000099` removed (bank 99's only line) | refused: bank 99, in rows 8 and 24, isn't in the accounts file |
