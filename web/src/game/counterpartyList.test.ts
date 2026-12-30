import { describe, expect, it } from "vitest";
import type { AlertView } from "../api/generated/AlertView";
import type { ClientView } from "../api/generated/ClientView";
import type { GameView } from "../api/generated/GameView";
import type { TxnView } from "../api/generated/TxnView";
import { alertParties, counterpartyList, type CounterpartyRow } from "./counterpartyList";

// A hand-made client Z with two accounts, through day 3. Its bank's home currency is the pound; a
// euro is £0.88 ($1.1 at $1.25 a pound).
//   k1 pays in £100 on day 1 and £20 on day 3 at 09:00, and is paid £30 on day 3 at 10:00.
//   k2 pays in £40 on day 1 and €50 on day 2, and is quiet on day 3.
//   k3 is new on day 3: paid €2,000 at 12:00.
//   Z moves £500 between its own accounts on day 3 at 08:00.
const RATE = { GBP: 1, EUR: 0.88 };
const txn = (
  id: string,
  day: number,
  hour: number,
  from: string,
  to: string,
  amount: number,
  currency: "GBP" | "EUR" = "GBP",
): TxnView => ({
  id,
  day,
  minute: hour * 60,
  from,
  to,
  amount_paid: amount,
  currency_paid: currency,
  amount_received: amount,
  currency_received: currency,
  home_paid: amount * RATE[currency],
  home_received: amount * RATE[currency],
  format: "ach",
  reference: id,
  alerts: [],
});
const z: ClientView = {
  id: "Z",
  name: "Zed",
  accounts: [
    { id: "z1", number: "1", bank_name: "Ours" },
    { id: "z2", number: "2", bank_name: "Ours" },
  ],
} as unknown as ClientView;
const view = {
  clients: [z],
  counterparties: [
    { account: "k1", name: "Kay One", number: "11", bank_name: "Theirs" },
    { account: "k2", name: "Kay Two", number: "12", bank_name: "Theirs" },
    { account: "k3", name: "Kay Three", number: "13", bank_name: "Elsewhere" },
  ],
  transactions: [
    txn("a", 1, 9, "k1", "z1", 100),
    txn("b", 1, 10, "k2", "z1", 40),
    txn("c", 2, 9, "k2", "z2", 50, "EUR"),
    txn("d", 3, 8, "z1", "z2", 500),
    txn("e", 3, 9, "k1", "z1", 20),
    txn("f", 3, 10, "z1", "k1", 30),
    txn("g", 3, 12, "z1", "k3", 2000, "EUR"),
  ],
  facts: {
    first_seen: [
      { client: "Z", counterparty: "k1", day: 1 },
      { client: "Z", counterparty: "k2", day: 1 },
      { client: "Z", counterparty: "k3", day: 3 },
      { client: "Y", counterparty: "k1", day: 3 },
    ],
  },
} as unknown as GameView;

const list = counterpartyList(view, z, 3);
const row = (rows: CounterpartyRow[], name: string) => rows.find((r) => r.name === name)!;

describe("counterpartyList", () => {
  it("splits the counterparties into today's and the quiet ones, most recently active first", () => {
    expect(list.today.map((r) => r.name)).toEqual(["Kay Three", "Kay One", "Own accounts"]);
    expect(list.quiet.map((r) => r.name)).toEqual(["Kay Two"]);
  });

  it("holds every payment once, latest first, and counts today's", () => {
    const k1 = row(list.today, "Kay One");
    expect(k1.payments.map((t) => t.id)).toEqual(["f", "e", "a"]);
    expect(k1.today).toBe(2);
    const all = [...list.today, ...list.quiet].flatMap((r) => r.payments.map((t) => t.id));
    expect(all.sort()).toEqual(["a", "b", "c", "d", "e", "f", "g"]);
  });

  it("totals money in and money out apart, since day 1", () => {
    expect(row(list.today, "Kay One").totals).toEqual([
      { direction: "in", value: 120 },
      { direction: "out", value: 30 },
    ]);
    expect(row(list.today, "Kay Three").totals).toEqual([{ direction: "out", value: 1760 }]);
    expect(row(list.today, "Own accounts").totals).toEqual([{ direction: "own", value: 500 }]);
  });

  it("totals every currency in the home one", () => {
    // £40, and €50 = £44.
    const [total] = row(list.quiet, "Kay Two").totals;
    expect(total!.value).toBeCloseTo(84);
  });

  it("marks a counterparty new only on its first day with this client", () => {
    expect([...list.today, ...list.quiet].filter((r) => r.isNew).map((r) => r.name)).toEqual([
      "Kay Three",
    ]);
  });

  it("names the counterparty's bank, and none for the client's own accounts", () => {
    expect(row(list.today, "Kay Three").bank).toBe("Elsewhere");
    expect(row(list.today, "Own accounts").bank).toBeNull();
  });
});

// An alert on Z that on day 3 measured days 1–3 and counted b and c (k2, £84 in), e and f (k1, £20
// in and £30 out), g (k3, £1,760 out) and h (k4, £60 out on day 2). It left out a, k1's £100 on
// day 1. k3 first appeared on day 3 and k4 on day 2; k1 and k2 are from day 1.
const withK4 = {
  ...view,
  transactions: [...view.transactions, txn("h", 2, 11, "z1", "k4", 60)].sort(
    (a, b) => a.day - b.day || a.minute - b.minute,
  ),
  facts: {
    ...view.facts,
    first_seen: [...view.facts.first_seen, { client: "Z", counterparty: "k4", day: 2 }],
  },
  counterparties: [
    ...view.counterparties,
    { account: "k4", name: "Kay Four", number: "14", bank_name: "Theirs" },
  ],
} as GameView;
const alertOn = (day: number, counted: string[]) =>
  ({
    updates: [{ day, counted, rationale: { window_from: 1, window_to: day } }],
  }) as unknown as AlertView;
const names = (rows: CounterpartyRow[]) => rows.map((r) => r.name);

describe("alertParties", () => {
  const parties = alertParties(withK4, z, alertOn(3, ["b", "c", "e", "f", "g", "h"]));

  it("puts who is new that day first, then who is new since the window began, then the rest", () => {
    expect(names(parties.today)).toEqual(["Kay Three"]);
    expect(names(parties.earlier)).toEqual(["Kay Four"]);
    expect(names(parties.known)).toEqual(["Kay Two", "Kay One"]);
  });

  it("tags only that day's as new", () => {
    const rows = [...parties.today, ...parties.earlier, ...parties.known];
    expect(names(rows.filter((r) => r.isNew))).toEqual(["Kay Three"]);
  });

  it("lists only the payments the alert counted", () => {
    // a is within the days it measured, but it wasn't counted.
    expect(row(parties.known, "Kay One").payments.map((t) => t.id)).toEqual(["f", "e"]);
    expect(row(parties.known, "Kay One").today).toBe(2);
    expect(row(parties.known, "Kay Two").payments.map((t) => t.id)).toEqual(["c", "b"]);
    expect(row(parties.known, "Kay Two").today).toBe(0);
  });

  it("orders each group by money moved, not by time", () => {
    // On day 1 k2 paid last, but k1 paid more.
    expect(names(alertParties(withK4, z, alertOn(1, ["a", "b"])).known)).toEqual([
      "Kay One",
      "Kay Two",
    ]);
  });

  it("calls nobody new on day 1, when everyone first appears", () => {
    const day1 = alertParties(withK4, z, alertOn(1, ["a", "b"]));
    expect([...day1.today, ...day1.earlier]).toEqual([]);
    expect(day1.known.map((r) => r.isNew)).toEqual([false, false]);
  });

  it("calls someone from before the window known", () => {
    const later = {
      updates: [{ day: 3, counted: ["h"], rationale: { window_from: 3, window_to: 3 } }],
    } as unknown as AlertView;
    expect(names(alertParties(withK4, z, later).known)).toEqual(["Kay Four"]);
  });
});
