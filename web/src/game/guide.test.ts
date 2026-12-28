import { describe, expect, it } from "vitest";
import type { GuideStep } from "../api/generated/GuideStep";
import { choicesBy, openClient } from "./guide";
import { litParts } from "./lit";

const step = (fields: Partial<GuideStep>): GuideStep => ({
  client: null,
  through_day: 2,
  light: [],
  title: "A step",
  text: [],
  question: null,
  decision: null,
  button: "Next",
  ...fields,
});

const close = { kind: "close", reason: "same mill" } as const;
const sar = { kind: "sar", reason: "strangers" } as const;

describe("openClient", () => {
  const steps = [step({}), step({ client: "A" }), step({}), step({ client: "B" })];

  it("is the step's client", () => {
    expect(openClient(steps, 1)).toBe("A");
    expect(openClient(steps, 3)).toBe("B");
  });

  it("stays on the last one named, and is nobody's before that", () => {
    expect(openClient(steps, 2)).toBe("A");
    expect(openClient(steps, 0)).toBeUndefined();
  });
});

describe("choicesBy", () => {
  const steps = [
    step({ client: "A", decision: close }),
    step({ client: "B" }),
    step({ client: "E", decision: sar }),
  ];

  it("holds the decisions so far, the step's own included", () => {
    expect(choicesBy(steps, 0)).toEqual({ A: close });
    expect(choicesBy(steps, 1)).toEqual({ A: close });
    expect(choicesBy(steps, 2)).toEqual({ A: close, E: sar });
  });
});

describe("litParts", () => {
  it("names each part in the step's order", () => {
    const light: GuideStep["light"] = [
      { part: "counterparty", name: "Morning Flour Co" },
      { part: "day", day: 1 },
      { part: "card" },
      { part: "totals" },
      { part: "graph" },
    ];
    expect(litParts(step({ light }))).toEqual([
      "counterparty:Morning Flour Co",
      "day:1",
      "card",
      "totals",
      "graph",
    ]);
  });

  it("looks for a counterparty in the alert lit with it", () => {
    const light: GuideStep["light"] = [
      { part: "counterparty", name: "Morning Flour Co" },
      { part: "alert", rule: "funnel_in" },
    ];
    expect(litParts(step({ light }))).toEqual(["counted:Morning Flour Co", "alert:funnel_in"]);
  });

  it("lights the decision too when the step makes one", () => {
    expect(litParts(step({ light: [{ part: "card" }], decision: { kind: "edd" } }))).toEqual([
      "card",
      "decision",
    ]);
  });
});
