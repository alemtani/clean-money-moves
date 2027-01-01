import { describe, expect, it } from "vitest";
import type { BracketRow } from "../api/generated/BracketRow";
import type { Score } from "../api/generated/Score";
import { bracketName, bracketRange, closedLine } from "./score";

// The worked example on the fixture (EXPECTED.md, "Scoring"): a second report catches E on day 4,
// with 2 of 9 alerts closed: 100 + 22 = 122.
const secondOnDay4: BracketRow = { bracket: { kind: "caught", attempt: 2, day: 4 }, floor: 100 };
const notCaught: BracketRow = { bracket: { kind: "not_caught" }, floor: 0 };

describe("bracketName and bracketRange", () => {
  it("names a catch by its report and day, with the points it spans", () => {
    expect(bracketName(secondOnDay4.bracket)).toBe("2nd report, day 4");
    expect(bracketName({ kind: "caught", attempt: 1, day: 2 })).toBe("1st report, day 2");
    expect(bracketRange(secondOnDay4)).toBe("100–199");
  });

  it("names the bottom bracket", () => {
    expect(bracketName(notCaught.bracket)).toBe("Not caught");
    expect(bracketRange(notCaught)).toBe("0–99");
  });
});

describe("closedLine", () => {
  const score = (bracket: BracketRow, closed: number, cameUp: number, total: number): Score => ({
    bracket,
    clients: [],
    alerts_closed: closed,
    alerts_came_up: cameUp,
    total,
  });

  it("says how many alerts were closed and the points they made in the bracket", () => {
    expect(closedLine(score(secondOnDay4, 2, 9, 122))).toBe(
      "You closed 2 of the 9 alerts that came up: 22 of 99 points.",
    );
  });

  it("says so when none came up", () => {
    expect(closedLine(score(notCaught, 0, 0, 0))).toBe("No alerts came up to close.");
  });
});
