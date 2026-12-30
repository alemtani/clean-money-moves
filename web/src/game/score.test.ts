import { describe, expect, it } from "vitest";
import type { BracketRow } from "../api/generated/BracketRow";
import type { ClientPoints } from "../api/generated/ClientPoints";
import type { GameView } from "../api/generated/GameView";
import type { PointsRule } from "../api/generated/PointsRule";
import type { Score } from "../api/generated/Score";
import { bracketName, bracketRange, creditLine, gradedScore, num, pointsRule, reasonFor } from "./score";

// PRD §3.6's worked example on the fixture (EXPECTED.md, "Scoring"): N = 3, max = 30; B closed
// on day 2 (p = 1), C closed on day 3 (p = 0.5), a wrong SAR on D on day 3, E caught on day 4,
// A still open. Earned 19.5, bracket "2nd attempt, day 4", score 164.

const secondOnDay4: BracketRow = { bracket: { kind: "caught", attempt: 2, day: 4 }, floor: 100 };

describe("num", () => {
  it("drops trailing zeros and keeps at most two decimals", () => {
    expect(num(3)).toBe("3");
    expect(num(4.2)).toBe("4.2");
    expect(num(4.199999999)).toBe("4.2");
    expect(num(0.875)).toBe("0.88");
  });
});

describe("bracketName and bracketRange", () => {
  it("names a catch by its attempt and day, with the points it spans", () => {
    expect(bracketName(secondOnDay4.bracket)).toBe("2nd attempt, day 4");
    expect(bracketName({ kind: "caught", attempt: 1, day: 2 })).toBe("1st attempt, day 2");
    expect(bracketRange(secondOnDay4)).toBe("100–199");
  });

  it("names the bottom bracket", () => {
    const notCaught: BracketRow = { bracket: { kind: "not_caught" }, floor: 0 };
    expect(bracketName(notCaught.bracket)).toBe("Not caught");
    expect(bracketRange(notCaught)).toBe("0–99");
  });
});

describe("pointsRule", () => {
  const rule = (c: PointsRule & { points: number }): string =>
    pointsRule({ client: "X", ...c } as ClientPoints);

  it("says how each client was decided, with no formula", () => {
    expect(rule({ rule: "closed_innocent", day: 3, days_left: 2, credit: 0.5, points: 4.5 })).toBe(
      "Closed on day 3, innocent",
    );
    expect(rule({ rule: "open_innocent", points: 3 })).toBe(
      "Still open at the end, innocent: half points",
    );
    expect(rule({ rule: "sar_on_innocent", day: 3, points: 0 })).toBe("SAR on day 3, innocent");
    expect(rule({ rule: "caught", day: 4, credit: 1, points: 6 })).toBe(
      "SAR on day 4 caught them",
    );
    expect(rule({ rule: "closed_launderer", day: 2, points: 0 })).toBe(
      "Closed on day 2, the launderer",
    );
    expect(rule({ rule: "launderer_open", points: 0 })).toBe("Never reported, the launderer");
  });
});

describe("creditLine", () => {
  const caught = (credit: number): ClientPoints => ({
    client: "E",
    rule: "caught",
    day: 4,
    credit,
    points: 6 * credit,
  });

  it("says how much credit a graded reason got", () => {
    expect(creditLine(caught(1))).toBe("Full credit for this reason");
    expect(creditLine(caught(0.5))).toBe("Half credit for this reason");
    expect(creditLine(caught(0))).toBe("No credit for this reason");
  });

  it("is null where no reason was graded", () => {
    expect(creditLine({ client: "D", rule: "sar_on_innocent", day: 3, points: 0 })).toBeNull();
    expect(creditLine({ client: "A", rule: "open_innocent", points: 3 })).toBeNull();
  });
});

describe("reasonFor", () => {
  // C closed on day 3; the SAR on D on day 3 cleared it; the SAR on E ended the game, so E isn't
  // among the resolved.
  const view = {
    resolved: [
      { client: "C", name: "Testmoor Athletic FC", day: 3, reason: "Renewals." },
      { client: "D", name: "Test Travel", day: 3, reason: "Foreign payments." },
    ],
    sars: [
      { index: 1, day: 3, client: "D", result: "innocent", reason: "Foreign payments." },
      { index: 2, day: 4, client: "E", result: "launderer", reason: "Strangers." },
    ],
  } as unknown as GameView;

  it("finds the reason given for a close or a SAR", () => {
    expect(reasonFor(view, "C")).toBe("Renewals.");
    expect(reasonFor(view, "D")).toBe("Foreign payments.");
    expect(reasonFor(view, "E")).toBe("Strangers.");
  });

  it("is null for a client never decided on", () => {
    expect(reasonFor(view, "A")).toBeNull();
  });
});

describe("gradedScore", () => {
  const score: Score = { decision_days: 3, clients: [], earned: 12, max: 30, total: 39 };

  it("is the stored score once grading is ready or wasn't needed", () => {
    expect(gradedScore({ status: "ready", score })).toBe(score);
    expect(gradedScore({ status: "not_needed", score })).toBe(score);
  });

  it("is null while grading is pending or after it failed", () => {
    expect(gradedScore({ status: "pending" })).toBeNull();
    expect(gradedScore({ status: "failed" })).toBeNull();
  });
});
