import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { checkAgain, soonest } from "./checkAgain";

beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
});

describe("checkAgain", () => {
  it("asks after each wait and shows the answers", async () => {
    const shown: number[] = [];
    let asked = 0;
    const stop = checkAgain(1000, async () => ++asked, (n) => shown.push(n));

    await vi.advanceTimersByTimeAsync(999);
    expect(asked).toBe(0);
    await vi.advanceTimersByTimeAsync(1);
    expect(shown).toEqual([1]);
    await vi.advanceTimersByTimeAsync(1000);
    expect(shown).toEqual([1, 2]);
    stop();
  });

  it("keeps asking after a failed call", async () => {
    const shown: string[] = [];
    const answers = [() => Promise.reject(new Error("offline")), () => Promise.resolve("559")];
    const stop = checkAgain(1000, () => answers.shift()!(), (s) => shown.push(s));

    await vi.advanceTimersByTimeAsync(1000);
    expect(shown).toEqual([]);
    await vi.advanceTimersByTimeAsync(1000);
    expect(shown).toEqual(["559"]);
    stop();
  });

  it("waits for a slow answer before asking again", async () => {
    let asked = 0;
    const stop = checkAgain(1000, () => (asked++, new Promise(() => {})), () => undefined);

    await vi.advanceTimersByTimeAsync(10_000);
    expect(asked).toBe(1);
    stop();
  });

  it("once stopped, never asks again or shows an answer on its way", async () => {
    const shown: string[] = [];
    let asked = 0;
    let answer: (s: string) => void = () => undefined;
    const ask = () => (asked++, new Promise<string>((resolve) => (answer = resolve)));
    const stop = checkAgain(1000, ask, (s) => shown.push(s));

    await vi.advanceTimersByTimeAsync(1000);
    stop();
    answer("late");
    await vi.advanceTimersByTimeAsync(10_000);
    expect(asked).toBe(1);
    expect(shown).toEqual([]);
  });
});

describe("soonest", () => {
  it("is the shortest wait given, or null with none", () => {
    expect(soonest([null, 30_000, 1000])).toBe(1000);
    expect(soonest([null, null])).toBeNull();
    expect(soonest([])).toBeNull();
  });
});
