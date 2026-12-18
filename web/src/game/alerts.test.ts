import { describe, expect, it } from "vitest";
import type { AlertUpdateView } from "../api/generated/AlertUpdateView";
import type { AlertView } from "../api/generated/AlertView";
import type { GameView } from "../api/generated/GameView";
import type { TxnView } from "../api/generated/TxnView";
import {
  alertMeta,
  alertsOf,
  alertTxnIds,
  clientAlerts,
  marker,
  rationaleText,
  ruleName,
} from "./alerts";

// The fixture's one alert, al_1 on D, as EXPECTED.md ("Alerts") works it out: opened at 17:00 on
// day 3 measuring days 2–3, updated at 17:00 on day 4 measuring days 3–4.
const opened: AlertUpdateView = {
  day: 3,
  minute: 1020,
  change: "opened",
  txns: ["t09", "t17", "t20", "t38", "t39", "t27"],
  rationale: {
    rule: "rapid_movement",
    window_from: 2,
    window_to: 3,
    money_in_usd: 11250,
    money_out_usd: 9800,
    share_out: 9800 / 11250,
    min_share_out: 0.8,
    min_money_in_usd: 10000,
  },
};
const updated: AlertUpdateView = {
  day: 4,
  minute: 1020,
  change: "updated",
  txns: ["t32", "t40", "t41", "t34"],
  rationale: {
    rule: "rapid_movement",
    window_from: 3,
    window_to: 4,
    money_in_usd: 21250,
    money_out_usd: 18200,
    share_out: 18200 / 21250,
    min_share_out: 0.8,
    min_money_in_usd: 10000,
  },
};
const onDay3: AlertView = {
  id: "al_1",
  client: "D",
  rule: "rapid_movement",
  updates: [opened],
};
const onDay4: AlertView = { ...onDay3, updates: [opened, updated] };

describe("rationaleText", () => {
  it("gives the share that went out, of what came in, against the rule", () => {
    expect(rationaleText(opened.rationale)).toBe(
      "87% of US$11,250.00 received went out within days 2–3 (rule: 80%, with at least US$10,000.00 in)",
    );
    expect(rationaleText(updated.rationale)).toBe(
      "86% of US$21,250.00 received went out within days 3–4 (rule: 80%, with at least US$10,000.00 in)",
    );
  });

  it("names a single day on day 1, where the window can't start earlier", () => {
    const day1 = { ...opened.rationale, window_from: 1, window_to: 1 };
    expect(rationaleText(day1)).toContain("within day 1 (");
  });
});

describe("marker", () => {
  it("is new on the day the alert opened, updated on a day it grew, else nothing", () => {
    expect(marker(onDay3, 3)).toBe("new");
    expect(marker(onDay4, 4)).toBe("updated");
    expect(marker(onDay4, 5)).toBe(null);
  });
});

describe("alertMeta", () => {
  it("gives the days covered, the last change and the transactions held", () => {
    expect(alertMeta(onDay3)).toBe("Days 2–3 · opened day 3, 17:00 · 6 transactions");
    expect(alertMeta(onDay4)).toBe("Days 2–4 · updated day 4, 17:00 · 10 transactions");
  });

  it("holds every update's transactions, in the order they were added", () => {
    expect(alertTxnIds(onDay4)).toEqual([...opened.txns, ...updated.txns]);
  });
});

describe("ruleName", () => {
  it("is the rulebook's name for the rule", () => {
    expect(ruleName("rapid_movement")).toBe("Rapid movement of funds");
  });
});

describe("clientAlerts", () => {
  // Made-up alerts: B's last updated at 09:00 on day 3, D's at 17:00 on day 3 and its second at
  // 17:00 too, A's on day 2. The server sends them in rulebook, then opening, order.
  const at = (id: string, client: string, day: number, minute: number): AlertView => ({
    ...onDay3,
    id,
    client,
    updates: [{ ...opened, day, minute }],
  });
  const view = {
    alerts: [at("al_1", "D", 3, 1020), at("al_2", "D", 2, 600), at("al_3", "D", 3, 1020)],
  } as unknown as GameView;

  it("lists the client's alerts, most recently updated first, ties in the server's order", () => {
    expect(clientAlerts(view, "D").map((a) => a.id)).toEqual(["al_1", "al_3", "al_2"]);
    expect(clientAlerts(view, "A")).toEqual([]);
  });
});

describe("alertsOf", () => {
  it("is the alerts the transaction names", () => {
    const view = { alerts: [onDay3] } as unknown as GameView;
    expect(alertsOf(view, { alerts: ["al_1"] } as TxnView)).toEqual([onDay3]);
    expect(alertsOf(view, { alerts: [] as string[] } as TxnView)).toEqual([]);
  });
});
