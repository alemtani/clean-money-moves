import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import type { GameView } from "../api/generated/GameView";
import { clientName, clientTransactions, lastDay, staleNotice } from "./clients";

// Fixture accounts and transactions (v1.json), only the fields clientTransactions reads.
const account = (id: string) => ({ id, number: id, bank_name: "Fixture Bank" });
const view = {
  clients: [
    { id: "A", accounts: [account("acc_a1")] },
    { id: "B", accounts: [account("acc_b1")] },
    { id: "C", accounts: [account("acc_c1")] },
    { id: "D", accounts: [account("acc_d1"), account("acc_d2")] },
  ],
  transactions: [
    { id: "t01", day: 1, from: "acc_a1", to: "acc_x_flour" },
    { id: "t04", day: 1, from: "acc_x_employer", to: "acc_b1" },
    { id: "t26", day: 3, from: "acc_c1", to: "acc_c1" },
    { id: "t29", day: 3, from: "acc_b1", to: "acc_a1" },
    { id: "t31", day: 3, from: "acc_d1", to: "acc_d2" },
  ],
} as unknown as GameView;
const ids = (client: string) =>
  clientTransactions(view, view.clients.find((c) => c.id === client)!).map((t) => t.id);

describe("clientTransactions", () => {
  it("keeps the transactions with either side in one of the client's accounts, in view order", () => {
    expect(ids("A")).toEqual(["t01", "t29"]); // paying out, then B paying A
    expect(ids("B")).toEqual(["t04", "t29"]); // paid in, then paying A
  });

  it("lists a transfer between a client's own accounts once", () => {
    expect(ids("C")).toEqual(["t26"]);
    expect(ids("D")).toEqual(["t31"]); // D's two accounts
  });
});

// The fixture file itself, so the property runs over every client on every day it has.
type Fixture = {
  clients: { id: string }[];
  accounts: { id: string; holder: { client?: string } }[];
  transactions: { id: string; day: number; from: string; to: string }[];
  answer: { cash_out_day: number };
};
const fixture: Fixture = JSON.parse(
  readFileSync(new URL("../../../fixtures/scenarios/fixture/v1.json", import.meta.url), "utf8"),
);

/** The fixture's view through `day`, with only the fields clientTransactions reads. */
const fixtureView = (day: number) =>
  ({
    clients: fixture.clients.map((c) => ({
      id: c.id,
      accounts: fixture.accounts.filter((a) => a.holder.client === c.id).map((a) => account(a.id)),
    })),
    transactions: fixture.transactions.filter((t) => t.day <= day),
  }) as unknown as GameView;

describe("clientTransactions on the fixture", () => {
  // Days 1 to k: the player's days, and day k's full release too.
  const days = Array.from({ length: fixture.answer.cash_out_day }, (_, i) => i + 1);

  it.each(days)("through day %i, a tab lists each of its client's transactions once", (day) => {
    const v = fixtureView(day);
    const inView = new Set(v.transactions.map((t) => t.id));
    for (const client of v.clients) {
      const mine = new Set(client.accounts.map((a) => a.id));
      const listed = clientTransactions(v, client).map((t) => t.id);
      for (const t of v.transactions) {
        const expected = mine.has(t.from) || mine.has(t.to) ? 1 : 0;
        const times = listed.filter((id) => id === t.id).length;
        expect(times, `${client.id} lists ${t.id}`).toBe(expected);
      }
      const outside = listed.filter((id) => !inView.has(id));
      expect(outside, `${client.id} lists only the view's transactions`).toEqual([]);
    }
  });
});

describe("staleNotice", () => {
  const moved = "This game moved on in another tab.";

  it("names the action that wasn't applied", () => {
    const sar = { client: "A", decision: "sar" as const, reason: "cash" };
    expect(staleNotice({ type: "end_day", decisions: [] })).toBe(
      `${moved} Your End day wasn't applied.`,
    );
    expect(staleNotice({ type: "end_day", decisions: [sar] })).toBe(
      `${moved} Your End day wasn't applied.`,
    );
    expect(staleNotice({ type: "give_up" })).toBe(`${moved} Your Give up wasn't applied.`);
  });
});

describe("clientName", () => {
  const named = {
    clients: [{ id: "A", name: "Test Street Bakery", accounts: [] }],
    resolved: [
      { client: "C", name: "Testmoor Athletic FC", resolution: "cleared", day: 2, reason: "x" },
    ],
  } as unknown as GameView;

  it("names an open client, a resolved one, or falls back to the ID", () => {
    expect(clientName(named, "A")).toBe("Test Street Bakery");
    expect(clientName(named, "C")).toBe("Testmoor Athletic FC");
    expect(clientName(named, "Z")).toBe("Z");
  });
});

describe("lastDay", () => {
  it("is the last day in the view's facts: the current day, or a day window's last day", () => {
    const through = (days: number[]) =>
      ({
        facts: { days: days.map((day) => ({ day, weekday: "thursday" })) },
      }) as unknown as GameView;
    expect(lastDay(through([1, 2, 3]))).toBe(3);
    expect(lastDay(through([1]))).toBe(1);
  });
});
