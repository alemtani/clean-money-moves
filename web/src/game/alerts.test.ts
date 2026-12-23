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
  shortText,
  splitByDay,
} from "./alerts";

// The fixture's rapid movement alert, al_9 on D, as EXPECTED.md ("Alerts") works it out: opened
// at 17:00 on day 3 measuring days 2–3, updated at 17:00 on day 4 measuring days 3–4.
const opened: AlertUpdateView = {
  day: 3,
  minute: 1020,
  change: "opened",
  txns: ["t17", "t20", "t38", "t39", "t27"],
  rationale: {
    rule: "rapid_movement",
    window_from: 2,
    window_to: 3,
    money_in_usd: 11250,
    money_out_usd: 9100,
    share_out: 9100 / 11250,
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
    money_out_usd: 17500,
    share_out: 17500 / 21250,
    min_share_out: 0.8,
    min_money_in_usd: 10000,
  },
};
const onDay3: AlertView = {
  id: "al_9",
  client: "D",
  rule: "rapid_movement",
  updates: [opened],
};
const onDay4: AlertView = { ...onDay3, updates: [opened, updated] };

describe("rationaleText", () => {
  it("gives the share that went out, of what came in, against the rule", () => {
    expect(rationaleText(opened.rationale)).toBe(
      "81% of US$11,250.00 received went out within days 2–3 (rule: 80%, with at least US$10,000.00 in)",
    );
    expect(rationaleText(updated.rationale)).toBe(
      "82% of US$21,250.00 received went out within days 3–4 (rule: 80%, with at least US$10,000.00 in)",
    );
  });

  it("names a single day on day 1, where the window can't start earlier", () => {
    const day1 = { ...opened.rationale, window_from: 1, window_to: 1 };
    expect(rationaleText(day1)).toContain("within day 1 (");
  });

  // The other rules' numbers are the fixture's (EXPECTED.md, "Alerts") where it raises them,
  // and made up where it doesn't.
  it("gives a funnel's counterparties and how many are new", () => {
    expect(
      rationaleText({
        rule: "funnel_in",
        window_from: 2,
        window_to: 4,
        senders: 6,
        new_senders: 4,
        min_senders: 5,
        min_new: 3,
      }),
    ).toBe("6 senders on days 2–4, 4 of them new (rule: 5 senders, 3 of them new)");
    expect(
      rationaleText({
        rule: "funnel_out",
        window_from: 1,
        window_to: 3,
        recipients: 5,
        new_recipients: 3,
        min_recipients: 5,
        min_new: 3,
      }),
    ).toBe("5 recipients on days 1–3, 3 of them new (rule: 5 recipients, 3 of them new)");
  });

  it("names only the way that went over the card, or both", () => {
    // al_2, D: on day 1 only its $700 out was over; on day 3 both ways were.
    const day = (window: number, moneyIn: number, inOver: boolean, moneyOut: number) =>
      rationaleText({
        rule: "above_expected_profile",
        window_from: window,
        window_to: window,
        money_in_usd: moneyIn,
        expected_in_usd: 625,
        in_over: inOver,
        money_out_usd: moneyOut,
        expected_out_usd: 437.5,
        out_over: true,
        max_share: 1.5,
      });
    expect(day(1, 625, false, 700)).toBe(
      "US$700.00 out on day 1, against the card's US$437.50 a day (rule: over 150%)",
    );
    expect(day(3, 10625, true, 9100)).toBe(
      "US$10,625.00 in on day 3, against the card's US$625.00 a day; " +
        "US$9,100.00 out on day 3, against the card's US$437.50 a day (rule: over 150%)",
    );
  });

  it("gives a day's volume against the average before it", () => {
    // al_10, D on day 3.
    expect(
      rationaleText({
        rule: "change_from_previous",
        window_from: 3,
        window_to: 3,
        volume_usd: 19725,
        previous_average_usd: 1325,
        min_multiple: 3,
        min_volume_usd: 10000,
      }),
    ).toBe(
      "US$19,725.00 in and out on day 3, 14.9× the US$1,325.00 daily average before it " +
        "(rule: 3.0×, at least US$10,000.00)",
    );
  });

  it("says when a foreign day had nothing foreign before it", () => {
    const foreign = (previous: number) =>
      rationaleText({
        rule: "foreign_activity",
        window_from: 2,
        window_to: 2,
        foreign_usd: 10500,
        previous_average_usd: previous,
        min_multiple: 3,
        min_foreign_usd: 10000,
      });
    expect(foreign(0)).toBe(
      "US$10,500.00 in foreign currencies on day 2, with none on the days before " +
        "(rule: 3.0×, at least US$10,000.00)",
    );
    expect(foreign(3500)).toContain("3.0× the US$3,500.00 daily average before it");
  });

  it("gives similar payments' range and total, and round amounts' count", () => {
    expect(
      rationaleText({
        rule: "similar_amounts",
        window_from: 1,
        window_to: 3,
        direction: "in",
        count: 3,
        total_usd: 10418.75,
        lowest_usd: 3375,
        highest_usd: 3543.75,
        min_count: 3,
        max_spread: 0.05,
        min_total_usd: 10000,
      }),
    ).toBe(
      "3 payments in from US$3,375.00 to US$3,543.75 on days 1–3, US$10,418.75 together " +
        "(rule: 3 within 5% of each other, at least US$10,000.00)",
    );
    // al_8, D on day 3.
    expect(
      rationaleText({
        rule: "round_amounts",
        window_from: 1,
        window_to: 3,
        count: 5,
        min_count: 3,
        unit: 1000,
      }),
    ).toBe("5 payments in exact multiples of 1,000 on days 1–3 (rule: 3)");
  });
});

describe("shortText", () => {
  // Each line is the same measurement as the full rationale's, without the rule's thresholds.
  it("says what came in and went out, or who paid and how many are new", () => {
    expect(shortText(opened.rationale)).toBe("US$11.3k came in, US$9.1k went straight out");
    expect(
      shortText({
        rule: "funnel_in",
        window_from: 2,
        window_to: 4,
        senders: 6,
        new_senders: 4,
        min_senders: 5,
        min_new: 3,
      }),
    ).toBe("6 senders in 3 days, 4 new");
    expect(
      shortText({
        rule: "funnel_out",
        window_from: 1,
        window_to: 2,
        recipients: 5,
        new_recipients: 3,
        min_recipients: 5,
        min_new: 3,
      }),
    ).toBe("5 recipients in 2 days, 3 new");
  });

  it("names only the way that went over the card, or both", () => {
    const profile = (inOver: boolean, outOver: boolean) =>
      shortText({
        rule: "above_expected_profile",
        window_from: 3,
        window_to: 3,
        money_in_usd: 10625,
        expected_in_usd: 625,
        in_over: inOver,
        money_out_usd: 9100,
        expected_out_usd: 437.5,
        out_over: outOver,
        max_share: 1.5,
      });
    expect(profile(true, false)).toBe("US$10.6k in, US$625 expected");
    expect(profile(false, true)).toBe("US$9.1k out, US$438 expected");
    expect(profile(true, true)).toBe("US$10.6k in, US$625 expected; US$9.1k out, US$438 expected");
  });

  it("compares a day with the average before it, or says there was nothing before", () => {
    const change = (previous: number) =>
      shortText({
        rule: "change_from_previous",
        window_from: 3,
        window_to: 3,
        volume_usd: 19725,
        previous_average_usd: previous,
        min_multiple: 3,
        min_volume_usd: 10000,
      });
    expect(change(1325)).toBe("US$19.7k moved, 15× its usual day");
    expect(change(4500)).toBe("US$19.7k moved, 4.4× its usual day");
    expect(change(0)).toBe("US$19.7k moved, none before");
    const foreign = (previous: number) =>
      shortText({
        rule: "foreign_activity",
        window_from: 2,
        window_to: 2,
        foreign_usd: 10500,
        previous_average_usd: previous,
        min_multiple: 3,
        min_foreign_usd: 10000,
      });
    expect(foreign(3500)).toBe("US$10.5k in foreign currency, 3× its usual day");
    expect(foreign(0)).toBe("US$10.5k in foreign currency, none before");
  });

  it("gives similar payments' size, or their range once rounding shows one", () => {
    const similar = (lowest: number, highest: number) =>
      shortText({
        rule: "similar_amounts",
        window_from: 1,
        window_to: 3,
        direction: "in",
        count: 3,
        total_usd: 10418.75,
        lowest_usd: lowest,
        highest_usd: highest,
        min_count: 3,
        max_spread: 0.05,
        min_total_usd: 10000,
      });
    expect(similar(3500, 3500)).toBe("3 payments in, US$3.5k each");
    expect(similar(3375, 3543.75)).toBe("3 payments in, US$3.38k to US$3.54k each");
  });

  it("counts round payments", () => {
    expect(
      shortText({
        rule: "round_amounts",
        window_from: 1,
        window_to: 3,
        count: 5,
        min_count: 3,
        unit: 1000,
      }),
    ).toBe("5 payments in round thousands");
  });
});

describe("splitByDay", () => {
  it("sets the alerts opened or updated on the day apart from the earlier ones", () => {
    expect(splitByDay([onDay4, onDay3], 4)).toEqual({ today: [onDay4], earlier: [onDay3] });
    expect(splitByDay([onDay3], 3)).toEqual({ today: [onDay3], earlier: [] });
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
    expect(alertMeta(onDay3)).toBe("Days 2–3 · opened day 3, 17:00 · 5 transactions");
    expect(alertMeta(onDay4)).toBe("Days 2–4 · updated day 4, 17:00 · 9 transactions");
  });

  it("names a single day as a day", () => {
    const oneDay: AlertUpdateView = {
      ...opened,
      txns: ["t20"],
      rationale: {
        rule: "round_amounts",
        window_from: 3,
        window_to: 3,
        count: 3,
        min_count: 3,
        unit: 1000,
      },
    };
    expect(alertMeta({ ...onDay3, updates: [oneDay] })).toBe(
      "Day 3 · opened day 3, 17:00 · 1 transaction",
    );
  });

  it("holds every update's transactions, in the order they were added", () => {
    expect(alertTxnIds(onDay4)).toEqual([...opened.txns, ...updated.txns]);
  });
});

describe("ruleName", () => {
  it("is the rulebook's name for the rule", () => {
    expect(ruleName("rapid_movement")).toBe("Rapid movement of funds");
    expect(ruleName("above_expected_profile")).toBe("Activity above expected profile");
    expect(ruleName("foreign_activity")).toBe("Foreign activity");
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
    expect(alertsOf(view, { alerts: ["al_9"] } as TxnView)).toEqual([onDay3]);
    expect(alertsOf(view, { alerts: [] as string[] } as TxnView)).toEqual([]);
  });
});
