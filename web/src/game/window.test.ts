import { describe, expect, it } from "vitest";
import type { GameView } from "../api/generated/GameView";
import { through, windowView } from "./window";

// Clients C and D of the fixture (v1.json) through day 3, with only the fields windowView reads.
// The alerts are made up: C's opened on day 2 and updated on day 3, D's opened on day 3.
const totals = (day: number) => ({ day, money_in_usd: 0, money_out_usd: 0, net_flow_usd: 0 });
const status = { state: "playing", day: 3, weekday: "saturday", sars_left: 2, sar_candidates: [] };
const view = {
  status,
  counterparties: ["acc_x_booking", "acc_x_s1", "acc_x_s2", "acc_x_r1", "acc_x_b1"].map(
    (account) => ({ account, name: account, number: account, bank_name: "Fixture Bank" }),
  ),
  transactions: [
    { id: "t05", day: 1, from: "acc_x_booking", to: "acc_c1", alerts: ["al_1"] },
    { id: "t06", day: 1, from: "acc_x_s1", to: "acc_c1", alerts: [] },
    { id: "t13", day: 2, from: "acc_x_b1", to: "acc_d1", alerts: ["al_2"] },
    { id: "t17", day: 2, from: "acc_x_booking", to: "acc_c1", alerts: ["al_1"] },
    { id: "t18", day: 2, from: "acc_x_s2", to: "acc_c1", alerts: ["al_1"] },
    { id: "t27", day: 3, from: "acc_c1", to: "acc_x_r1", alerts: ["al_1"] },
    { id: "t31", day: 3, from: "acc_d1", to: "acc_d2", alerts: [] },
  ],
  alerts: [
    {
      id: "al_1",
      client: "C",
      updates: [
        { day: 2, txns: ["t05", "t17"] },
        { day: 3, txns: ["t18", "t27"] },
      ],
    },
    { id: "al_2", client: "D", updates: [{ day: 3, txns: ["t13"] }] },
  ],
  facts: {
    days: [
      { day: 1, weekday: "thursday" },
      { day: 2, weekday: "friday" },
      { day: 3, weekday: "saturday" },
    ],
    daily: [
      { client: "C", days: [totals(1), totals(2), totals(3)] },
      { client: "D", days: [totals(1), totals(2), totals(3)] },
    ],
    first_seen: [
      { client: "C", counterparty: "acc_x_booking", day: 1 },
      { client: "C", counterparty: "acc_x_s1", day: 1 },
      { client: "C", counterparty: "acc_x_s2", day: 2 },
      { client: "C", counterparty: "acc_x_r1", day: 3 },
      { client: "D", counterparty: "acc_x_b1", day: 2 },
    ],
  },
} as unknown as GameView;

describe("windowView", () => {
  const shown = windowView(view, 2);

  it("keeps the transactions of days 1 and 2 only, in view order", () => {
    expect(shown.transactions.map((t) => t.id)).toEqual(["t05", "t06", "t13", "t17", "t18"]);
  });

  it("cuts the days and each client's daily totals to days 1 and 2", () => {
    expect(shown.facts.days.map((d) => d.day)).toEqual([1, 2]);
    expect(shown.facts.daily.map((c) => [c.client, c.days.map((d) => d.day)])).toEqual([
      ["C", [1, 2]],
      ["D", [1, 2]],
    ]);
  });

  it("drops first appearances and counterparties seen only after day 2", () => {
    expect(shown.facts.first_seen.map((f) => f.counterparty)).toEqual([
      "acc_x_booking",
      "acc_x_s1",
      "acc_x_s2",
      "acc_x_b1",
    ]);
    expect(shown.counterparties.map((c) => c.account)).toEqual([
      "acc_x_booking",
      "acc_x_s1",
      "acc_x_s2",
      "acc_x_b1",
    ]);
  });

  it("keeps each alert as it stood on day 2, and only the alerts open by then", () => {
    expect(shown.alerts.map((a) => [a.id, a.updates.map((u) => u.day)])).toEqual([["al_1", [2]]]);
  });

  it("tags each transaction with the alerts holding it on day 2", () => {
    // t18 joins al_1 on day 3 and t13 is al_2's, which opens on day 3: neither shows yet.
    expect(shown.transactions.map((t) => [t.id, t.alerts])).toEqual([
      ["t05", ["al_1"]],
      ["t06", []],
      ["t13", []],
      ["t17", ["al_1"]],
      ["t18", []],
    ]);
  });

  it("leaves the game's status alone", () => {
    expect(shown.status).toBe(status);
  });

  it("returns the view itself through today or later", () => {
    expect(windowView(view, 3)).toBe(view);
    expect(windowView(view, 4)).toBe(view);
  });
});

describe("through", () => {
  it("is today with no window", () => {
    expect(through(null, 3)).toBe(3);
  });

  it("is the window's day while today is the day it was set on", () => {
    expect(through({ through: 1, setOn: 3 }, 3)).toBe(1);
  });

  it("goes back to today once the day has ended", () => {
    expect(through({ through: 1, setOn: 3 }, 4)).toBe(4);
  });
});
