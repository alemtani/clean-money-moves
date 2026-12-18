import { describe, expect, it } from "vitest";
import type { Choices } from "./decisions";
import { forgetOtherDays, keepChoices, keptChoices } from "./kept";

// The day's unfinished choices, kept on the device per game and day (DESIGN.md §4, "Refresh, quit
// and come back"). A game's day is its view version: it moves on with every action. The ids are
// the fixture's (EXPECTED.md): game g_1 opens at version 0, so End day on day 2 makes it 1.

function memoryStorage(initial: Record<string, string> = {}) {
  const items = new Map(Object.entries(initial));
  return {
    items,
    getItem: (k: string) => items.get(k) ?? null,
    setItem: (k: string, v: string) => void items.set(k, v),
    removeItem: (k: string) => void items.delete(k),
  };
}

const day2: Choices = {
  A: { kind: "close", reason: "Same supplier, same amounts, both days." },
  E: { kind: "sar", reason: "" },
  B: { kind: "edd" },
};

describe("keepChoices and keptChoices", () => {
  it("give back the day's choices for the same game and version", () => {
    const storage = memoryStorage();
    keepChoices(storage, "g_1", 0, day2);
    expect(keptChoices(storage, "g_1", 0)).toEqual(day2);
  });

  it("store them under the game's own key, as JSON with the version", () => {
    const storage = memoryStorage();
    keepChoices(storage, "g_1", 0, { A: { kind: "close", reason: "renewals" } });
    expect([...storage.items.keys()]).toEqual(["ftml.choices.g_1"]);
    expect(JSON.parse(storage.items.get("ftml.choices.g_1")!)).toEqual({
      version: 0,
      choices: { A: { kind: "close", reason: "renewals" } },
    });
  });

  it("replace the game's earlier choices", () => {
    const storage = memoryStorage();
    keepChoices(storage, "g_1", 0, day2);
    keepChoices(storage, "g_1", 0, { D: { kind: "close", reason: "x" } });
    expect(keptChoices(storage, "g_1", 0)).toEqual({ D: { kind: "close", reason: "x" } });
  });

  it("keep each game's choices apart", () => {
    const storage = memoryStorage();
    keepChoices(storage, "g_1", 0, day2);
    keepChoices(storage, "g_2", 0, { D: { kind: "close", reason: "x" } });
    expect(keptChoices(storage, "g_1", 0)).toEqual(day2);
    expect(keptChoices(storage, "g_2", 0)).toEqual({ D: { kind: "close", reason: "x" } });
  });
});

describe("keptChoices", () => {
  it("is empty with nothing kept", () => {
    expect(keptChoices(memoryStorage(), "g_1", 0)).toEqual({});
  });

  it("is empty once the game has moved on to another version", () => {
    const storage = memoryStorage();
    keepChoices(storage, "g_1", 0, day2);
    expect(keptChoices(storage, "g_1", 1)).toEqual({});
  });

  it("is empty when what's kept isn't JSON, or isn't a day's choices", () => {
    for (const kept of ["{", "null", "[]", '{"version":0}', '{"version":"0","choices":{}}']) {
      const storage = memoryStorage({ "ftml.choices.g_1": kept });
      expect(keptChoices(storage, "g_1", 0)).toEqual({});
    }
  });

  it("drops any entry that isn't a choice, and keeps the rest", () => {
    const kept = {
      version: 0,
      choices: {
        A: { kind: "close", reason: "renewals" },
        B: { kind: "freeze" },
        C: { kind: "sar" },
        D: { kind: "sar", reason: 7 },
        E: "edd",
        F: { kind: "edd" },
      },
    };
    const storage = memoryStorage({ "ftml.choices.g_1": JSON.stringify(kept) });
    expect(keptChoices(storage, "g_1", 0)).toEqual({
      A: { kind: "close", reason: "renewals" },
      F: { kind: "edd" },
    });
  });
});

describe("forgetOtherDays", () => {
  it("clears what's kept from an earlier version: the day ended", () => {
    const storage = memoryStorage();
    keepChoices(storage, "g_1", 0, day2);
    forgetOtherDays(storage, "g_1", 1);
    expect(storage.items.size).toBe(0);
  });

  it("leaves today's choices, and other games'", () => {
    const storage = memoryStorage();
    keepChoices(storage, "g_1", 1, day2);
    keepChoices(storage, "g_2", 0, day2);
    forgetOtherDays(storage, "g_1", 1);
    expect(keptChoices(storage, "g_1", 1)).toEqual(day2);
    expect(keptChoices(storage, "g_2", 0)).toEqual(day2);
  });

  it("clears what can't be read", () => {
    const storage = memoryStorage({ "ftml.choices.g_1": "{" });
    forgetOtherDays(storage, "g_1", 1);
    expect(storage.items.size).toBe(0);
  });
});
