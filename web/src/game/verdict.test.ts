import { describe, expect, it } from "vitest";
import type { GameView } from "../api/generated/GameView";
import type { SarView } from "../api/generated/SarView";
import { endingSar, nearMiss } from "./verdict";

// Fixture games (EXPECTED.md, "The state machine on the fixture"): k = 4, play runs days 1 to 3.
const sar = (index: number, day: number, client: string, result: SarView["result"]) =>
  ({ index, day, client, result, reason: "why" }) as SarView;
const ended = (last_day: number, sars: SarView[], due_out: number | null = null) =>
  ({ status: { state: "ended", last_day, due_out }, sars }) as unknown as GameView;

describe("endingSar", () => {
  it("is the last SAR when it was filed on the game's last day", () => {
    const wrongOnDay3 = sar(1, 3, "D", "innocent"); // money_gone: no day 4 to hear it on
    expect(endingSar(ended(3, [wrongOnDay3]))).toBe(wrongOnDay3);
    const right = sar(1, 2, "C", "launderer"); // caught
    expect(endingSar(ended(2, [right]))).toBe(right);
    const second = sar(2, 3, "A", "innocent"); // out_of_sars
    expect(endingSar(ended(3, [sar(1, 2, "D", "innocent"), second]))).toBe(second);
  });

  it("is none when End day ended the game after the SAR's morning", () => {
    expect(endingSar(ended(3, [sar(1, 2, "D", "innocent")]))).toBeNull();
  });

  it("is none with no SARs, or while playing", () => {
    expect(endingSar(ended(3, []))).toBeNull();
    const playing = { status: { state: "playing", day: 3 }, sars: [sar(1, 2, "D", "innocent")] };
    expect(endingSar(playing as unknown as GameView)).toBeNull();
  });
});

describe("nearMiss", () => {
  it("says when the SAR went in and when the cash-out was due, for a last-day catch", () => {
    // Caught on day 3; the cash-out t36 is at 00:40 on day 4.
    expect(nearMiss(ended(3, [sar(1, 3, "C", "launderer")], 40))).toBe(
      "Your SAR went in at close of business on day 3. The last payment was due out at 00:40.",
    );
  });

  it("is none when the server sends no time", () => {
    expect(nearMiss(ended(2, [sar(1, 2, "C", "launderer")]))).toBeNull();
    const playing = { status: { state: "playing", day: 3 }, sars: [] };
    expect(nearMiss(playing as unknown as GameView)).toBeNull();
  });
});
