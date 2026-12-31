import { describe, expect, it } from "vitest";
import type { AlertRule } from "../api/generated/AlertRule";
import type { AlertUpdateView } from "../api/generated/AlertUpdateView";
import type { AlertView } from "../api/generated/AlertView";
import type { GameView } from "../api/generated/GameView";
import type { Rationale } from "../api/generated/Rationale";
import type { TxnView } from "../api/generated/TxnView";
import {
  alertMeta,
  clientAlerts,
  marker,
  rationaleText,
  ruleMeaning,
  ruleName,
  ruleNames,
  shortText,
  singledOut,
  splitByDay,
} from "./alerts";

// The fixture's rapid movement alert, al_9 on D, as EXPECTED.md ("Alerts") works it out: opened
// at 17:00 on day 3 measuring days 2–3, updated at 17:00 on day 4 measuring days 3–4. Amounts are in
// the fixture's home currency, at $1.25 a pound.
const opened: AlertUpdateView = {
  day: 3,
  minute: 1020,
  change: "opened",
  txns: ["t17", "t20", "t38", "t39", "t27"],
  counted: ["t17", "t20", "t38", "t39", "t27"],
  singled_out: [],
  rationale: {
    rule: "rapid_movement",
    window_from: 2,
    window_to: 3,
    money_in_home: 9000,
    money_out_home: 7280,
    share_out: 9100 / 11250,
    min_share_out: 0.8,
    min_money_in_home: 8000,
  },
};
const updated: AlertUpdateView = {
  day: 4,
  minute: 1020,
  change: "updated",
  txns: ["t32", "t40", "t41", "t34"],
  counted: ["t38", "t39", "t27", "t32", "t40", "t41", "t34"],
  singled_out: [],
  rationale: {
    rule: "rapid_movement",
    window_from: 3,
    window_to: 4,
    money_in_home: 17000,
    money_out_home: 14000,
    share_out: 17500 / 21250,
    min_share_out: 0.8,
    min_money_in_home: 8000,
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
    expect(rationaleText(opened.rationale, "GBP")).toBe(
      "81% of £9k received went out within days 2–3 (rule: 80%, with at least £8k in)",
    );
    expect(rationaleText(updated.rationale, "GBP")).toBe(
      "82% of £17k received went out within days 3–4 (rule: 80%, with at least £8k in)",
    );
  });

  it("gives a multiple once more went out than came in", () => {
    const sent = (moneyIn: number, moneyOut: number) =>
      rationaleText(
        {
          ...(opened.rationale as Extract<Rationale, { rule: "rapid_movement" }>),
          money_in_home: moneyIn,
          money_out_home: moneyOut,
          share_out: moneyOut / moneyIn,
        },
        "GBP",
      );
    const rule = "(rule: 80%, with at least £8k in)";
    expect(sent(9_000, 9_000)).toBe(`100% of £9k received went out within days 2–3 ${rule}`);
    expect(sent(9_000, 9_270)).toBe(
      `1.03× as much went out as came in within days 2–3: £9k in, £9.27k out ${rule}`,
    );
    expect(sent(1_250_000, 15_380_000_000)).toBe(
      `12,300× as much went out as came in within days 2–3: £1.25m in, £15.4bn out ${rule}`,
    );
  });

  it("names a single day on day 1, where the window can't start earlier", () => {
    const day1 = { ...opened.rationale, window_from: 1, window_to: 1 };
    expect(rationaleText(day1, "GBP")).toContain("within day 1 (");
  });

  // The other rules' numbers are the fixture's (EXPECTED.md, "Alerts") where it raises them,
  // and made up where it doesn't.
  it("gives a funnel's counterparties and how many are new", () => {
    expect(
      rationaleText(
        {
          rule: "funnel_in",
          window_from: 2,
          window_to: 4,
          senders: 6,
          new_senders: 4,
          new_today: 1,
          min_senders: 5,
          min_new: 3,
        },
        "GBP",
      ),
    ).toBe("6 senders on days 2–4, 4 of them first-timers, 1 today (rule: 5 senders, 3 first-timers)",
    );
    expect(
      rationaleText(
        {
          rule: "funnel_out",
          window_from: 1,
          window_to: 3,
          recipients: 5,
          new_recipients: 3,
          new_today: 3,
          min_recipients: 5,
          min_new: 3,
        },
        "GBP",
      ),
    ).toBe("5 recipients on days 1–3, 3 of them first-timers, all today " +
        "(rule: 5 recipients, 3 first-timers)",
    );
  });

  it("names only the way that went over the card, or both", () => {
    // al_2, D: on day 1 only its £560 out was over; on day 3 both ways were.
    const day = (window: number, moneyIn: number, inOver: boolean, moneyOut: number) =>
      rationaleText(
        {
          rule: "above_expected_profile",
          window_from: window,
          window_to: window,
          money_in_home: moneyIn,
          expected_in_home: 500,
          in_over: inOver,
          money_out_home: moneyOut,
          expected_out_home: 350,
          out_over: true,
          max_share: 1.5,
        },
        "GBP",
      );
    expect(day(1, 500, false, 560)).toBe(
      "£560 out on day 1, against the card's £350 a day (rule: over 150%)",
    );
    expect(day(3, 8500, true, 7280)).toBe(
      "£8.5k in on day 3, against the card's £500 a day; " +
        "£7.28k out on day 3, against the card's £350 a day (rule: over 150%)",
    );
  });

  it("gives a day's volume against the average before it", () => {
    // al_10, D on day 3.
    expect(
      rationaleText(
        {
          rule: "change_from_previous",
          window_from: 3,
          window_to: 3,
          volume_home: 15780,
          previous_average_home: 1060,
          min_multiple: 3,
          min_volume_home: 8000,
        },
        "GBP",
      ),
    ).toBe(
      "£15.8k in and out on day 3, 14.9× the £1.06k daily average before it " +
        "(rule: 3.0×, at least £8k)",
    );
  });

  it("says when a foreign day had nothing foreign before it", () => {
    const foreign = (previous: number) =>
      rationaleText(
        {
          rule: "foreign_activity",
          window_from: 2,
          window_to: 2,
          foreign_home: 8400,
          currencies: ["AUD", "EUR"],
          previous_average_home: previous,
          min_multiple: 3,
          min_foreign_home: 8000,
        },
        "GBP",
      );
    expect(foreign(0)).toBe(
      "£8.4k in foreign currencies (AUD, EUR) on day 2, with none on the days before " +
        "(rule: 3.0×, at least £8k)",
    );
    expect(foreign(2800)).toContain("3.0× the £2.8k daily average before it");
  });

  it("gives similar payments of one rounded size as that size", () => {
    expect(
      rationaleText(
        {
          rule: "similar_amounts",
          window_from: 1,
          window_to: 3,
          direction: "out",
          count: 3,
          total_home: 8401.5,
          lowest_home: 2800,
          highest_home: 2801,
          min_count: 3,
          max_spread: 0.05,
          min_total_home: 8000,
        },
        "GBP",
      ),
    ).toBe(
      "3 payments out, £2.8k each, on days 1–3, £8.4k together " +
        "(rule: 3 within 5% of each other, at least £8k)",
    );
  });

  it("gives similar payments' range and total, and round amounts' count", () => {
    expect(
      rationaleText(
        {
          rule: "similar_amounts",
          window_from: 1,
          window_to: 3,
          direction: "in",
          count: 3,
          total_home: 8335,
          lowest_home: 2700,
          highest_home: 2835,
          min_count: 3,
          max_spread: 0.05,
          min_total_home: 8000,
        },
        "GBP",
      ),
    ).toBe(
      "3 payments in, £2.7k to £2.84k each, on days 1–3, £8.34k together " +
        "(rule: 3 within 5% of each other, at least £8k)",
    );
    // al_8, D on day 3.
    expect(
      rationaleText(
        {
          rule: "round_amounts",
          window_from: 1,
          window_to: 3,
          count: 5,
          min_count: 3,
          unit: 1000,
        },
        "GBP",
      ),
    ).toBe("5 payments in exact multiples of 1,000 on days 1–3 (rule: 3)");
  });
});

describe("ruleMeaning", () => {
  // The rule asks for 5 senders with 3 of them new, so an alert can have fewer than half new.
  it("doesn't say most of a funnel's counterparties are new", () => {
    expect(ruleMeaning("funnel_in")).toBe("Many senders within a few days, several of them first-timers.");
    expect(ruleMeaning("funnel_out")).toBe(
      "Many recipients within a few days, several of them first-timers.",
    );
  });
});

describe("shortText", () => {
  // Each line is the same measurement as the full rationale's, without the rule's thresholds.
  it("says what came in and went out, or who paid and how many are new", () => {
    expect(shortText(opened.rationale, "GBP")).toBe("£9k came in, £7.28k went straight out");
    expect(
      shortText(
        {
          rule: "funnel_in",
          window_from: 2,
          window_to: 4,
          senders: 6,
          new_senders: 4,
          new_today: 1,
          min_senders: 5,
          min_new: 3,
        },
        "GBP",
      ),
    ).toBe("6 senders in 3 days, 4 of them first-timers, 1 today");
    expect(
      shortText(
        {
          rule: "funnel_out",
          window_from: 1,
          window_to: 2,
          recipients: 5,
          new_recipients: 3,
          new_today: 3,
          min_recipients: 5,
          min_new: 3,
        },
        "GBP",
      ),
    ).toBe("5 recipients in 2 days, 3 of them first-timers, all today");
  });

  it("says when no first-timer is from today", () => {
    const quiet = {
      rule: "funnel_out",
      window_from: 2,
      window_to: 4,
      recipients: 9,
      new_recipients: 4,
      new_today: 0,
      min_recipients: 5,
      min_new: 3,
    } as const;
    expect(shortText(quiet, "GBP")).toBe(
      "9 recipients in 3 days, 4 of them first-timers, none today",
    );
  });

  it("names only the way that went over the card, or both", () => {
    const profile = (inOver: boolean, outOver: boolean) =>
      shortText(
        {
          rule: "above_expected_profile",
          window_from: 3,
          window_to: 3,
          money_in_home: 8500,
          expected_in_home: 500,
          in_over: inOver,
          money_out_home: 7280,
          expected_out_home: 350,
          out_over: outOver,
          max_share: 1.5,
        },
        "GBP",
      );
    expect(profile(true, false)).toBe("£8.5k in, £500 expected");
    expect(profile(false, true)).toBe("£7.28k out, £350 expected");
    expect(profile(true, true)).toBe("£8.5k in, £500 expected; £7.28k out, £350 expected");
  });

  it("compares a day with the average before it, or says there was nothing before", () => {
    const change = (previous: number) =>
      shortText(
        {
          rule: "change_from_previous",
          window_from: 3,
          window_to: 3,
          volume_home: 15780,
          previous_average_home: previous,
          min_multiple: 3,
          min_volume_home: 8000,
        },
        "GBP",
      );
    expect(change(1060)).toBe("£15.8k moved, 15× its usual day");
    expect(change(3600)).toBe("£15.8k moved, 4.4× its usual day");
    expect(change(0)).toBe("£15.8k moved, none before");
    const foreign = (previous: number) =>
      shortText(
        {
          rule: "foreign_activity",
          window_from: 2,
          window_to: 2,
          foreign_home: 8400,
          currencies: ["AUD", "EUR"],
          previous_average_home: previous,
          min_multiple: 3,
          min_foreign_home: 8000,
        },
        "GBP",
      );
    expect(foreign(2800)).toBe("£8.4k in foreign currency (AUD, EUR), 3× its usual day");
    expect(foreign(0)).toBe("£8.4k in foreign currency (AUD, EUR), none before");
  });

  it("gives similar payments' size, or their range once rounding shows one", () => {
    const similar = (lowest: number, highest: number) =>
      shortText(
        {
          rule: "similar_amounts",
          window_from: 1,
          window_to: 3,
          direction: "in",
          count: 3,
          total_home: 8335,
          lowest_home: lowest,
          highest_home: highest,
          min_count: 3,
          max_spread: 0.05,
          min_total_home: 8000,
        },
        "GBP",
      );
    expect(similar(2800, 2800)).toBe("3 payments in, £2.8k each");
    expect(similar(2700, 2835)).toBe("3 payments in, £2.7k to £2.84k each");
  });

  it("counts round payments", () => {
    expect(
      shortText(
        {
          rule: "round_amounts",
          window_from: 1,
          window_to: 3,
          count: 5,
          min_count: 3,
          unit: 1000,
        },
        "GBP",
      ),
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
  // Day 4 measures days 3–4, so it counts neither t17, from day 2, nor t20 (EXPECTED.md).
  it("gives the days last measured, the last change and the transactions counted", () => {
    expect(alertMeta(onDay3)).toBe("Days 2–3 · opened day 3, 17:00 · 5 transactions");
    expect(alertMeta(onDay4)).toBe("Days 3–4 · updated day 4, 17:00 · 7 transactions");
  });

  it("names a single day as a day", () => {
    const oneDay: AlertUpdateView = {
      ...opened,
      counted: ["t20"],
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

describe("singledOut", () => {
  // D's round amounts al_8 as EXPECTED.md ("Singled out") has it: five payments on day 3, three
  // more on day 4. Rapid movement measures the whole client, so it singles out none.
  const update = (day: number, singled_out: string[]) => ({ day, singled_out }) as AlertUpdateView;
  const alert = (id: string, client: string, rule: AlertRule, updates: AlertUpdateView[]) =>
    ({ id, client, rule, updates }) as AlertView;
  const rapid = alert("al_9", "D", "rapid_movement", [update(3, []), update(4, [])]);
  const round = alert("al_8", "D", "round_amounts", [
    update(3, ["t02", "t09", "t20", "t38", "t39"]),
    update(4, ["t32", "t40", "t41"]),
  ]);
  const similar = alert("al_x", "D", "similar_amounts", [update(4, ["t32"])]);
  const other = alert("al_6", "A", "round_amounts", [update(3, ["t01", "t08", "t19"])]);
  const view = { alerts: [rapid, round, similar, other] } as unknown as GameView;

  it("is the payments the client's alerts single out that day, each with those alerts", () => {
    expect([...singledOut(view, "D", 4)]).toEqual([
      ["t32", [round, similar]],
      ["t40", [round]],
      ["t41", [round]],
    ]);
    expect([...singledOut(view, "D", 3).keys()]).toEqual(["t02", "t09", "t20", "t38", "t39"]);
    expect([...singledOut(view, "D", 2)]).toEqual([]);
  });

  it("names the rules over several payments once each", () => {
    const day4 = singledOut(view, "D", 4);
    expect(ruleNames(day4, ["t40", "t32", "t41"])).toEqual([
      "Round amounts",
      "Same or similar amounts",
    ]);
    expect(ruleNames(day4, ["t34"])).toEqual([]);
  });
});
