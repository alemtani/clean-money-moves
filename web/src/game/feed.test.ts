import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import type { ClientView } from "../api/generated/ClientView";
import type { GameView } from "../api/generated/GameView";
import type { TxnView } from "../api/generated/TxnView";
import { clientTransactions } from "./clients";
import {
  type FeedDay,
  type FeedFilter,
  type FeedRow,
  filterFeed,
  filterOptions,
  groupFeed,
  LATEST_FIRST,
  NO_FILTER,
  type SortKey,
  sortTxns,
  visibleRows,
} from "./feed";

// Expected values are worked out by hand from fixtures/scenarios/fixture/v1.json and its
// EXPECTED.md (USD per unit: GBP 1.25, EUR 1.1, AUD 0.7). The view is the fixture through day 3.
type Fixture = {
  banks: { id: string; name: string }[];
  accounts: {
    id: string;
    bank: string;
    number: string;
    holder: { kind: string; client?: string; name?: string };
  }[];
  clients: { id: string; name: string }[];
  transactions: Omit<TxnView, "usd_paid" | "usd_received">[];
  usd_rates: Record<string, number>;
};
const fixture: Fixture = JSON.parse(
  readFileSync(new URL("../../../fixtures/scenarios/fixture/v1.json", import.meta.url), "utf8"),
);
const bank = (id: string) => fixture.banks.find((b) => b.id === id)?.name ?? id;
const rate = (currency: string) => fixture.usd_rates[currency] ?? 1;

// EXPECTED.md, "First appearance of each counterparty, per client", through day 3.
const FIRST_SEEN: [string, string, number][] = [
  ["A", "acc_x_flour", 1],
  ["A", "acc_x_cards", 1],
  ["A", "acc_b1", 3],
  ["B", "acc_x_employer", 1],
  ["B", "acc_x_landlord", 3],
  ["B", "acc_a1", 3],
  ["C", "acc_x_b1", 2],
  ["C", "acc_x_b2", 2],
  ["C", "acc_x_b3", 2],
  ["C", "acc_x_b4", 2],
  ["D", "acc_x_tours", 1],
  ["D", "acc_x_holcards", 1],
  ["D", "acc_x_school", 3],
  ["E", "acc_x_booking", 1],
  ["E", "acc_x_s1", 1],
  ["E", "acc_x_s2", 2],
  ["E", "acc_x_s3", 2],
  ["E", "acc_x_r1", 3],
];

// EXPECTED.md, "Daily totals (USD)", money in and out for E and C through day 3.
const DAILY: Record<string, [number, number][]> = {
  E: [
    [1187.5, 0],
    [2437.5, 0],
    [62.5, 2200],
  ],
  C: [
    [0, 0],
    [2500, 0],
    [0, 0],
  ],
};

// EXPECTED.md, "Alerts": through day 3, rapid movement's al_9 holds these of D's (the
// fixture's other alerts are left out).
const AL_9_DAY_3 = ["t17", "t20", "t38", "t39", "t27"];

const view = {
  clients: fixture.clients.map((c) => ({
    id: c.id,
    name: c.name,
    accounts: fixture.accounts
      .filter((a) => a.holder.client === c.id)
      .map((a) => ({ id: a.id, number: a.number, bank_name: bank(a.bank) })),
  })),
  counterparties: fixture.accounts
    .filter((a) => a.holder.kind === "external")
    .map((a) => ({
      account: a.id,
      name: a.holder.name,
      number: a.number,
      bank_name: bank(a.bank),
    })),
  transactions: fixture.transactions
    .filter((t) => t.day <= 3)
    .map((t) => ({
      ...t,
      usd_paid: t.amount_paid * rate(t.currency_paid),
      usd_received: t.amount_received * rate(t.currency_received),
      alerts: AL_9_DAY_3.includes(t.id) ? ["al_9"] : [],
    })),
  facts: {
    days: [
      { day: 1, weekday: "thursday" },
      { day: 2, weekday: "friday" },
      { day: 3, weekday: "saturday" },
    ],
    daily: Object.entries(DAILY).map(([client, days]) => ({
      client,
      days: days.map(([money_in_usd, money_out_usd], i) => ({
        day: i + 1,
        money_in_usd,
        money_out_usd,
        net_flow_usd: 0,
      })),
    })),
    first_seen: FIRST_SEEN.map(([client, counterparty, day]) => ({
      client,
      counterparty,
      day,
    })),
  },
} as unknown as GameView;
const client = (id: string) => view.clients.find((c) => c.id === id)!;
const feedOf = (id: string, filter: FeedFilter = NO_FILTER) =>
  groupFeed(
    view,
    client(id),
    filterFeed(client(id), clientTransactions(view, client(id)), filter),
    filter !== NO_FILTER,
  );
const ids = (txns: TxnView[]) => txns.map((t) => t.id);
const summary = (r: FeedRow) => [r.direction, r.counterparty, ids(r.txns), r.firstSeen];
const allTxnIds = (days: FeedDay[]) => days.flatMap((d) => d.rows.flatMap((r) => ids(r.txns)));

describe("groupFeed on the fixture", () => {
  it("gives every day a header, latest first, with the server's day totals", () => {
    const days = feedOf("E");
    expect(days.map((d) => [d.day, d.weekday, d.inUsd, d.outUsd])).toEqual([
      [3, "saturday", 62.5, 2200],
      [2, "friday", 2437.5, 0],
      [1, "thursday", 1187.5, 0],
    ]);
  });

  it("puts a day's rows in time order, NEW on each counterparty's first day", () => {
    expect(feedOf("E").map((d) => d.rows.map(summary))).toEqual([
      [
        ["own", "acc_e1", ["t21"], false], // 09:00, E converts within its one account
        ["out", "acc_x_r1", ["t22"], true], // 09:05, first seen day 3
        ["in", "acc_x_booking", ["t25"], false], // 12:00, first seen day 1
      ],
      [
        ["in", "acc_x_booking", ["t14"], false],
        ["in", "acc_x_s2", ["t15"], true],
        ["in", "acc_x_s3", ["t16"], true],
      ],
      [
        ["in", "acc_x_booking", ["t04"], true],
        ["in", "acc_x_s1", ["t05"], true],
      ],
    ]);
  });

  it("totals the client's side: received when paid in, paid when paid out or moved", () => {
    const [t21, t22] = feedOf("E")[0]!.rows;
    expect([t21!.total, t21!.usd, t21!.formats, t21!.first, t21!.last]).toEqual([
      { value: 1800, currency: "GBP" },
      2250,
      ["ach"],
      540,
      540,
    ]);
    expect([t22!.total, t22!.usd]).toEqual([{ value: 2000, currency: "EUR" }, 2200]);
    // t21 moves pounds out as euros in: the client's side is the pounds paid.
    expect([t21!.currencies, t22!.currencies]).toEqual([["GBP"], ["EUR"]]);
  });

  it("shows a quiet day with no rows, and a move between two own accounts as an own row", () => {
    const days = feedOf("C");
    expect(days.map((d) => d.rows.map(summary))).toEqual([
      [["own", "acc_c2", ["t26"], false]],
      [
        ["in", "acc_x_b1", ["t10"], true],
        ["in", "acc_x_b2", ["t11"], true],
        ["in", "acc_x_b3", ["t12"], true],
        ["in", "acc_x_b4", ["t13"], true],
      ],
      [],
    ]);
  });

  it("sums the rows to the server's day totals when every transaction is shown", () => {
    // EXPECTED.md, "Daily totals (USD)": the rows' sums agree with facts.daily. A's day 3 counts
    // t24 from client B as money in; E's t21 and C's t26 count as neither; C's day 1 is empty.
    const summed = (id: string) =>
      groupFeed(view, client(id), clientTransactions(view, client(id)), true).map((d) => [
        d.day,
        d.inUsd,
        d.outUsd,
      ]);
    expect(summed("A")).toEqual([
      [3, 150, 1250],
      [2, 125, 1250],
      [1, 125, 1250],
    ]);
    expect(summed("E")).toEqual([
      [3, 62.5, 2200],
      [2, 2437.5, 0],
      [1, 1187.5, 0],
    ]);
    expect(summed("C")).toEqual([
      [3, 0, 0],
      [2, 2500, 0],
    ]);
  });

  it("drops no transaction: every client's transactions appear once, in some row", () => {
    for (const c of view.clients) {
      const listed = ids(clientTransactions(view, c));
      const grouped = allTxnIds(groupFeed(view, c, clientTransactions(view, c)));
      expect([...grouped].sort()).toEqual([...listed].sort());
    }
  });
});

// A hand-made client Z on one day: k1 pays in twice in different currencies and is paid once,
// k2 pays in once, and twelve more counterparties pay in, to overflow the day.
const z = {
  id: "Z",
  name: "Zed",
  accounts: [{ id: "acc_z", number: "1", bank_name: "Ours" }],
};
const txn = (
  id: string,
  minute: number,
  from: string,
  to: string,
  amount: number,
  currency: "GBP" | "EUR",
  format: TxnView["format"],
): TxnView => {
  const usd = amount * rate(currency);
  return {
    id,
    day: 1,
    minute,
    from,
    to,
    amount_paid: amount,
    currency_paid: currency,
    amount_received: amount,
    currency_received: currency,
    alerts: [],
    usd_paid: usd,
    usd_received: usd,
    format,
    reference: "",
  };
};
const zTxns: TxnView[] = [
  txn("z01", 480, "k1", "acc_z", 100, "GBP", "credit_card"),
  txn("z02", 540, "k2", "acc_z", 40, "GBP", "ach"),
  txn("z03", 600, "k1", "acc_z", 50, "EUR", "wire"),
  txn("z04", 660, "acc_z", "k1", 30, "GBP", "ach"),
  txn("z05", 700, "k1", "acc_z", 20, "GBP", "credit_card"),
  ...Array.from({ length: 12 }, (_, i) =>
    txn(`z${10 + i}`, 720 + i, `m${i}`, "acc_z", 10, "GBP", "cash"),
  ),
];
const zView = {
  clients: [z],
  counterparties: [],
  transactions: zTxns,
  facts: {
    days: [{ day: 1, weekday: "monday" }],
    daily: [],
    first_seen: [],
  },
} as unknown as GameView;
const zFeed = () => groupFeed(zView, z as ClientView, zTxns);

describe("groupFeed with repeats", () => {
  it("collapses a counterparty's payments one way into a row, and keeps the other way apart", () => {
    const rows = zFeed()[0]!.rows;
    expect(rows.slice(0, 3).map(summary)).toEqual([
      ["in", "k1", ["z01", "z03", "z05"], false],
      ["in", "k2", ["z02"], false],
      ["out", "k1", ["z04"], false],
    ]);
    // £100 = $125, €50 = $55, £20 = $25: mixed currencies, so the total is in USD.
    const k1 = rows[0]!;
    expect([k1.total, k1.usd, k1.formats, k1.first, k1.last]).toEqual([
      { value: 205, currency: "USD" },
      205,
      ["credit_card", "wire"],
      480,
      700,
    ]);
    // £30 out, one currency: the total stays in pounds.
    expect(rows[2]!.total).toEqual({ value: 30, currency: "GBP" });
    // The currencies behind each total, distinct, in order of first use.
    expect([k1.currencies, rows[2]!.currencies]).toEqual([["GBP", "EUR"], ["GBP"]]);
  });

  it("drops no transaction when a day overflows", () => {
    expect(zFeed()[0]!.rows).toHaveLength(15);
    expect(allTxnIds(zFeed()).sort()).toEqual(ids(zTxns).sort());
  });
});

describe("visibleRows", () => {
  it("shows five rows and counts the rest, until the day is expanded", () => {
    const rows = zFeed()[0]!.rows;
    const folded = visibleRows(rows, false);
    expect(folded.shown).toEqual(rows.slice(0, 5));
    expect(folded.more).toBe(10);
    expect(visibleRows(rows, true)).toEqual({ shown: rows, more: 0 });
  });

  it("has nothing more on a day of five rows or fewer", () => {
    const rows = zFeed()[0]!.rows;
    expect(visibleRows(rows.slice(0, 5), false)).toEqual({
      shown: rows.slice(0, 5),
      more: 0,
    });
    expect(visibleRows(rows, false, 15).more).toBe(0);
  });
});

describe("filterFeed", () => {
  const filtered = (id: string, filter: Partial<FeedFilter>) =>
    ids(
      filterFeed(client(id), clientTransactions(view, client(id)), {
        ...NO_FILTER,
        ...filter,
      }),
    );

  it("filters to the transactions in an alert", () => {
    expect(filtered("D", { alerted: "alerted" })).toEqual(AL_9_DAY_3);
    expect(filtered("D", { alerted: "alerted", direction: "out" })).toEqual(["t20", "t39"]);
    expect(filtered("E", { alerted: "alerted" })).toEqual([]);
  });

  it("filters by direction, own moves included", () => {
    expect(filtered("E", { direction: "in" })).toEqual(["t04", "t05", "t14", "t15", "t16", "t25"]);
    expect(filtered("E", { direction: "out" })).toEqual(["t22"]);
    expect(filtered("E", { direction: "own" })).toEqual(["t21"]);
    expect(filtered("B", { direction: "out" })).toEqual(["t23", "t24"]); // t24 pays client A
  });

  it("filters by format, by either currency, and by counterparty, together", () => {
    expect(filtered("A", { format: "credit_card" })).toEqual(["t07", "t18", "t24", "t28"]);
    expect(filtered("E", { currency: "EUR" })).toEqual(["t21", "t22"]); // t21 received in euros
    expect(filtered("E", { counterparty: "acc_x_booking" })).toEqual(["t04", "t14", "t25"]);
    expect(
      filtered("E", {
        currency: "GBP",
        direction: "in",
        counterparty: "acc_x_s2",
      }),
    ).toEqual(["t15"]);
  });

  it("totals a filtered day from its rows and hides the days nothing matches", () => {
    const totals = (days: FeedDay[]) => days.map((d) => [d.day, d.inUsd, d.outUsd]);
    // Out: only t22 (€2,000 = $2,200) on day 3; the in-payment t25 that day no longer counts.
    expect(totals(feedOf("E", { ...NO_FILTER, direction: "out" }))).toEqual([[3, 0, 2200]]);
    // LessonBook: t25, t14, t04 at £50 = $62.50 each, one a day.
    expect(totals(feedOf("E", { ...NO_FILTER, counterparty: "acc_x_booking" }))).toEqual([
      [3, 62.5, 0],
      [2, 62.5, 0],
      [1, 62.5, 0],
    ]);
    // Own accounts: t21 is a row but counts as neither in nor out, as in facts.daily.
    expect(totals(feedOf("E", { ...NO_FILTER, direction: "own" }))).toEqual([[3, 0, 0]]);
    // Nothing matches at all: no day is left.
    expect(feedOf("C", { ...NO_FILTER, direction: "out" })).toEqual([]);
  });
});

describe("filterOptions", () => {
  it("offers the client's formats, currencies and counterparties, in order of first use", () => {
    expect(filterOptions(view, client("E"), clientTransactions(view, client("E")))).toEqual({
      formats: ["credit_card", "ach"],
      currencies: ["GBP", "EUR"],
      counterparties: [
        { id: "acc_x_booking", name: "LessonBook Test Ltd" },
        { id: "acc_x_s1", name: "A. Pennyworth" },
        { id: "acc_x_s2", name: "B. Okonkwo-Hale" },
        { id: "acc_x_s3", name: "C. Marchetti" },
        { id: "acc_x_r1", name: "Rhein Fahrzeuge Test GmbH" },
      ],
    });
  });

  it("names another client as a counterparty", () => {
    const b = filterOptions(view, client("B"), clientTransactions(view, client("B")));
    expect(b.counterparties.map((c) => c.name)).toEqual([
      "Testco Payroll",
      "Lettings Test Ltd",
      "Test Street Bakery",
    ]);
  });
});

describe("sortTxns", () => {
  // E through day 3 (fixture): t04, t14, t25 LessonBook £50 card at 12:00 on days 1–3 ($62.50);
  // t05 Pennyworth £900 ACH d1 14:00 ($1,125); t15 Okonkwo-Hale £1,200 d2 15:30 ($1,500); t16
  // Marchetti £700 d2 16:10 ($875); t21 E to itself £1,800 d3 09:00 ($2,250, received €2,000);
  // t22 E to Rhein Fahrzeuge €2,000 d3 09:05 ($2,200).
  const e = clientTransactions(view, client("E"));
  const ids = (key: SortKey, descending: boolean) =>
    sortTxns(view, e, { key, descending }).map((t) => t.id);

  it("starts latest day first, in time order within a day", () => {
    const latest = sortTxns(view, e, LATEST_FIRST).map((t) => t.id);
    expect(latest).toEqual(["t21", "t22", "t25", "t14", "t15", "t16", "t04", "t05"]);
    expect(ids("day", false)).toEqual(["t04", "t05", "t14", "t15", "t16", "t21", "t22", "t25"]);
  });

  it("sorts amounts by USD, ties in latest-first order", () => {
    expect(ids("paid", true)).toEqual(["t21", "t22", "t15", "t05", "t16", "t25", "t14", "t04"]);
    expect(ids("paid", false)).toEqual(["t25", "t14", "t04", "t16", "t05", "t15", "t22", "t21"]);
  });

  it("sorts by time of day, names, format and reference as shown", () => {
    expect(ids("time", false)).toEqual(["t21", "t22", "t25", "t14", "t04", "t05", "t15", "t16"]);
    // A. Pennyworth, B. Okonkwo-Hale, C. Marchetti, Fixture School of Motoring, LessonBook.
    expect(ids("from", false)).toEqual(["t05", "t15", "t16", "t21", "t22", "t25", "t14", "t04"]);
    // Everything goes to E but t22, to Rhein Fahrzeuge Test GmbH.
    expect(ids("to", true)).toEqual(["t22", "t21", "t25", "t14", "t15", "t16", "t04", "t05"]);
    // ACH before Credit card.
    expect(ids("format", false)).toEqual(["t21", "t22", "t15", "t16", "t05", "t25", "t14", "t04"]);
    // BLOCK BOOKING, FX CONVERSION, INTENSIVE COURSE, LESSONBOOK ×3, LESSONS X10, VEHICLE PURCHASE
    const byReference = ["t05", "t21", "t16", "t25", "t14", "t04", "t15", "t22"];
    expect(ids("reference", false)).toEqual(byReference);
  });

  it("drops no transaction, whatever the column and direction", () => {
    const keys: SortKey[] = ["day", "time", "from", "to", "paid", "received"];
    keys.push("format", "reference");
    const all = view.transactions as TxnView[];
    for (const key of keys) {
      for (const descending of [true, false]) {
        const sorted = sortTxns(view, all, { key, descending }).map((t) => t.id);
        expect([...sorted].sort()).toEqual(all.map((t) => t.id).sort());
      }
    }
  });
});
