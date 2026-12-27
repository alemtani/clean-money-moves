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

// An alert on Z that opened on day 2 over days 1–2 (a, b, c), and on day 3 measured days 2–3: it
// adds e, f and g. Its window now holds c (k2, £44 in), e and f (k1, £20 in and £30 out) and
// g (k3, £1,760 out). Only k3 first appeared in it: k1 and k2 are from day 1.
const update = (day: number, from: number, txns: string[]) => ({
  day,
  txns,
  rationale: { window_from: from, window_to: day },
});
const alertOn = (...updates: ReturnType<typeof update>[]) => ({ updates }) as unknown as AlertView;
const opened = update(2, 1, ["a", "b", "c"]);
const names = (rows: CounterpartyRow[]) => rows.map((r) => r.name);

describe("alertParties", () => {
  const parties = alertParties(view, z, alertOn(opened, update(3, 2, ["e", "f", "g"])));

  it("puts who first appeared in the alert's window apart from who was there before", () => {
    expect(names(parties.fresh)).toEqual(["Kay Three"]);
    expect(parties.fresh.map((r) => r.isNew)).toEqual([true]);
    expect(names(parties.known)).toEqual(["Kay One", "Kay Two"]);
    expect(parties.known.map((r) => r.isNew)).toEqual([false, false]);
  });

  it("counts only the payments in the days it last measured", () => {
    // a (day 1) is out of the window; c (day 2) is still in it.
    expect(row(parties.known, "Kay One").payments.map((t) => t.id)).toEqual(["f", "e"]);
    expect(row(parties.known, "Kay One").today).toBe(2);
    expect(row(parties.known, "Kay Two").payments.map((t) => t.id)).toEqual(["c"]);
    expect(row(parties.known, "Kay Two").today).toBe(0);
  });

  it("orders each group by money moved, not by time", () => {
    // k2 moved £84 by its last payment on day 2, after k1's £100 on day 1.
    const day2 = alertParties(view, z, alertOn(opened));
    expect(names(day2.known)).toEqual(["Kay One", "Kay Two"]);
    // On day 1 k2 paid last, but k1 paid more.
    const day1 = alertParties(view, z, alertOn(update(1, 1, ["a", "b"])));
    expect(names(day1.known)).toEqual(["Kay One", "Kay Two"]);
  });

  it("calls nobody new on day 1, when everyone first appears", () => {
    expect(alertParties(view, z, alertOn(update(1, 1, ["a", "b"]))).fresh).toEqual([]);
  });
});
