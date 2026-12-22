import { describe, expect, it } from "vitest";
import type { BracketRow } from "../api/generated/BracketRow";
import type { ClientPoints } from "../api/generated/ClientPoints";
import type { PointsRule } from "../api/generated/PointsRule";
import type { Score } from "../api/generated/Score";
import { bracketName, bracketRange, gradedScore, num, pointsRule, totalSum } from "./score";

// PRD §3.6's worked example on the fixture (EXPECTED.md, "Scoring"): N = 3, max = 30; B closed
// on day 2 (p = 1), C closed on day 3 (p = 0.2), a wrong SAR on D on day 3, E caught on day 4,
// A still open. Earned 19.2, bracket "2nd attempt, day 4", score 163.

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
    pointsRule({ client: "X", ...c } as ClientPoints, 3);

  it("works out each rule with its numbers", () => {
    expect(rule({ rule: "closed_innocent", day: 3, days_left: 2, credit: 0.2, points: 4.2 })).toBe(
      "Closed on day 3, innocent: N + r × (1 + p) ÷ 2 = 3 + 2 × (1 + 0.2) ÷ 2",
    );
    expect(rule({ rule: "open_innocent", points: 3 })).toBe(
      "Still open at the end, innocent: half points, N = 3",
    );
    expect(rule({ rule: "sar_on_innocent", day: 3, points: 0 })).toBe(
      "SAR on day 3, innocent: 0",
    );
    expect(rule({ rule: "caught", day: 4, credit: 1, points: 6 })).toBe(
      "SAR on day 4 caught them: 2N × p = 2 × 3 × 1",
    );
    expect(rule({ rule: "closed_launderer", day: 2, points: 0 })).toBe(
      "Closed on day 2, the launderer: 0",
    );
    expect(rule({ rule: "launderer_open", points: 0 })).toBe("Never reported, the launderer: 0");
  });
});

describe("totalSum", () => {
  it("works the total out from the bracket's floor", () => {
    const score = { earned: 19.2, max: 30, total: 163 } as Score;
    expect(totalSum(score, secondOnDay4)).toBe("100 + ⌊99 × 19.2 ÷ 30⌋ = 163");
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
