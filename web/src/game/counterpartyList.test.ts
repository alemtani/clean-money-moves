import { describe, expect, it } from "vitest";
import type { ClientView } from "../api/generated/ClientView";
import type { GameView } from "../api/generated/GameView";
import type { TxnView } from "../api/generated/TxnView";
import { counterpartyList, type CounterpartyRow } from "./counterpartyList";

// A hand-made client Z with two accounts, through day 3. USD per unit: GBP 1.25, EUR 1.1.
//   k1 pays in £100 on day 1 and £20 on day 3 at 09:00, and is paid £30 on day 3 at 10:00.
//   k2 pays in £40 on day 1 and €50 on day 2, and is quiet on day 3.
//   k3 is new on day 3: paid €2,000 at 12:00.
//   Z moves £500 between its own accounts on day 3 at 08:00.
const RATE = { GBP: 1.25, EUR: 1.1 };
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
  usd_paid: amount * RATE[currency],
  usd_received: amount * RATE[currency],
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
      { direction: "in", value: 120, currency: "GBP" },
      { direction: "out", value: 30, currency: "GBP" },
    ]);
    expect(row(list.today, "Kay Three").totals).toEqual([
      { direction: "out", value: 2000, currency: "EUR" },
    ]);
    expect(row(list.today, "Own accounts").totals).toEqual([
      { direction: "own", value: 500, currency: "GBP" },
    ]);
  });

  it("totals mixed currencies in USD", () => {
    // £40 = $50 and €50 = $55.
    const [total] = row(list.quiet, "Kay Two").totals;
    expect(total!.currency).toBe("USD");
    expect(total!.value).toBeCloseTo(105);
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
