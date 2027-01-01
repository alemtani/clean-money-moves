import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import type { ClientView } from "../api/generated/ClientView";
import type { GameView } from "../api/generated/GameView";
import type { TxnView } from "../api/generated/TxnView";
import { clientTransactions } from "./clients";
import {
  type FeedFilter,
  filterFeed,
  filterOptions,
  LATEST_FIRST,
  NO_FILTER,
  type SortKey,
  sortTxns,
} from "./feed";

// Expected values are worked out by hand from fixtures/scenarios/fixture/v1.json and its
// EXPECTED.md (USD per unit: GBP 1.25, EUR 1.1, AUD 0.7; pounds are home). The view is the fixture through day 3.
type Fixture = {
  banks: { id: string; name: string }[];
  accounts: {
    id: string;
    bank: string;
    number: string;
    holder: { kind: string; client?: string; name?: string };
  }[];
  clients: { id: string; name: string }[];
  transactions: Omit<TxnView, "home_paid" | "home_received">[];
  usd_rates: Record<string, number>;
};
const fixture: Fixture = JSON.parse(
  readFileSync(new URL("../../../fixtures/scenarios/fixture/v1.json", import.meta.url), "utf8"),
);
const bank = (id: string) => fixture.banks.find((b) => b.id === id)?.name ?? id;
/** Pounds, the fixture's home currency, per unit. */
const rate = (currency: string) => (fixture.usd_rates[currency] ?? 1) / 1.25;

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

// EXPECTED.md, "Daily totals (£)", money in and out for E and C through day 3.
const DAILY: Record<string, [number, number][]> = {
  E: [
    [950, 0],
    [1950, 0],
    [50, 1760],
  ],
  C: [
    [0, 0],
    [2000, 0],
    [0, 0],
  ],
};

// EXPECTED.md, "Alerts": through day 3, rapid movement's al_9 holds these of D's (the
// fixture's other alerts are left out).
const AL_9_DAY_3 = ["t17", "t20", "t38", "t39", "t27"];

const clients = fixture.clients.map((c) => ({
  id: c.id,
  name: c.name,
  accounts: fixture.accounts
    .filter((a) => a.holder.client === c.id)
    .map((a) => ({ id: a.id, number: a.number, bank_name: bank(a.bank) })),
})) as unknown as ClientView[];
const client = (id: string) => clients.find((c) => c.id === id)!;

/** The view with this client in front. */
const view = (id: string) =>
  ({
    client: client(id),
    // Every other account, another client's under that client's name.
    counterparties: fixture.accounts
      .filter((a) => a.holder.client !== id)
      .map((a) => ({
        account: a.id,
        name: a.holder.name ?? client(a.holder.client!).name,
        number: a.number,
        bank_name: bank(a.bank),
      })),
    transactions: fixture.transactions
      .filter((t) => t.day <= 3)
      .map((t) => ({
        ...t,
        home_paid: t.amount_paid * rate(t.currency_paid),
        home_received: t.amount_received * rate(t.currency_received),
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
        days: days.map(([money_in_home, money_out_home], i) => ({
          day: i + 1,
          money_in_home,
          money_out_home,
        })),
      })),
      first_seen: FIRST_SEEN.map(([client, counterparty, day]) => ({
        client,
        counterparty,
        day,
      })),
    },
  }) as unknown as GameView;
const ids = (txns: TxnView[]) => txns.map((t) => t.id);

describe("filterFeed", () => {
  const filtered = (id: string, filter: Partial<FeedFilter>) =>
    ids(
      filterFeed(client(id), clientTransactions(view(id), client(id)), {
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
});

describe("filterOptions", () => {
  it("offers the client's formats, currencies and counterparties, in order of first use", () => {
    expect(filterOptions(view("E"), client("E"), clientTransactions(view("E"), client("E")))).toEqual({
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
    const b = filterOptions(view("B"), client("B"), clientTransactions(view("B"), client("B")));
    expect(b.counterparties.map((c) => c.name)).toEqual([
      "Testco Payroll",
      "Lettings Test Ltd",
      "Test Street Bakery",
    ]);
  });
});

describe("sortTxns", () => {
  // E through day 3 (fixture): t04, t14, t25 LessonBook £50 card at 12:00 on days 1–3;
  // t05 Pennyworth £900 ACH d1 14:00; t15 Okonkwo-Hale £1,200 d2 15:30; t16
  // Marchetti £700 d2 16:10; t21 E to itself £1,800 d3 09:00 (received €2,000, £1,760);
  // t22 E to Rhein Fahrzeuge €2,000 d3 09:05 (£1,760).
  const e = clientTransactions(view("E"), client("E"));
  const ids = (key: SortKey, descending: boolean) =>
    sortTxns(view("E"), e, { key, descending }).map((t) => t.id);

  it("starts latest day first, in time order within a day", () => {
    const latest = sortTxns(view("E"), e, LATEST_FIRST).map((t) => t.id);
    expect(latest).toEqual(["t21", "t22", "t25", "t14", "t15", "t16", "t04", "t05"]);
    expect(ids("day", false)).toEqual(["t04", "t05", "t14", "t15", "t16", "t21", "t22", "t25"]);
  });

  it("sorts amounts by their home-currency value, ties in latest-first order", () => {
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
    const all = view("E").transactions as TxnView[];
    for (const key of keys) {
      for (const descending of [true, false]) {
        const sorted = sortTxns(view("E"), all, { key, descending }).map((t) => t.id);
        expect([...sorted].sort()).toEqual(all.map((t) => t.id).sort());
      }
    }
  });
});
