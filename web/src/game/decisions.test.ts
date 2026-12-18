import { describe, expect, it } from "vitest";
import type { GameView } from "../api/generated/GameView";
import { batch, type Choices, closesEveryone, missingReasons, sarToday } from "./decisions";

// The fixture's open clients after C was cleared (EXPECTED.md, "The state machine on the
// fixture"): only the fields the helpers read.
const view = {
  clients: [{ id: "A" }, { id: "B" }, { id: "D" }, { id: "E" }],
} as unknown as GameView;

describe("batch", () => {
  it("is empty with every client on EDD", () => {
    expect(batch(view, {})).toEqual([]);
    expect(batch(view, { A: { kind: "edd" }, E: { kind: "edd" } })).toEqual([]);
  });

  it("holds each close and SAR in the view's client order, whatever order they were chosen in", () => {
    const choices: Choices = {
      E: { kind: "sar", reason: "strangers pay in once" },
      B: { kind: "edd" },
      A: { kind: "close", reason: "same supplier both days" },
    };
    expect(batch(view, choices)).toEqual([
      { client: "A", decision: "close", reason: "same supplier both days" },
      { client: "E", decision: "sar", reason: "strangers pay in once" },
    ]);
  });

  it("leaves out a choice for a client that's no longer open", () => {
    expect(batch(view, { C: { kind: "close", reason: "renewals" } })).toEqual([]);
  });
});

describe("missingReasons", () => {
  it("names each close or SAR with a blank reason", () => {
    const choices: Choices = {
      A: { kind: "close", reason: "" },
      B: { kind: "close", reason: "salary in" },
      D: { kind: "sar", reason: "  \n " },
      E: { kind: "edd" },
    };
    expect(missingReasons(view, choices)).toEqual(["A", "D"]);
    expect(missingReasons(view, {})).toEqual([]);
  });
});

describe("sarToday", () => {
  it("is the client with today's SAR, or none", () => {
    expect(sarToday(view, { A: { kind: "close", reason: "x" } })).toBeNull();
    expect(sarToday(view, { A: { kind: "close", reason: "x" }, D: { kind: "sar", reason: "" } })).toBe(
      "D",
    );
  });
});

describe("closesEveryone", () => {
  const close = { kind: "close", reason: "x" } as const;
  const sar = { kind: "sar", reason: "x" } as const;
  it("is true only when every open client is closed", () => {
    expect(closesEveryone(view, { A: close, B: close, D: close, E: close })).toBe(true);
    expect(closesEveryone(view, { A: close, B: close, D: close })).toBe(false);
    expect(closesEveryone(view, { A: close, B: close, D: close, E: sar })).toBe(false);
    expect(closesEveryone(view, {})).toBe(false);
  });
});
