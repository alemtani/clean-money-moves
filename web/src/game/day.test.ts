import { describe, expect, it } from "vitest";
import type { Intent } from "../api/client";
import type { GameView } from "../api/generated/GameView";
import { memoryStorage } from "../memoryStorage";
import { clock, dayStore, decide, endDay, endsAt, reportedToday, type DayPlay } from "./day";

const view = (version: number, game_id = "g-1") => ({ game_id, version }) as GameView;
const day: DayPlay = { version: 2, startedAt: 1000, decisions: [], sending: null };

describe("the day so far", () => {
  it("keeps each decision with its time, in order", () => {
    const after = decide(decide(day, "A", "close", 2000), "D", "report", 3000);
    expect(after.decisions).toEqual([
      { client: "A", decision: "close", at: 2000 },
      { client: "D", decision: "report", at: 3000 },
    ]);
  });

  it("has used the day's report once one client is reported", () => {
    const closed = decide(day, "A", "close", 2000);
    expect(reportedToday(closed)).toBe(false);
    expect(reportedToday(decide(closed, "D", "report", 3000))).toBe(true);
  });

  it("is sent whole, with its start and its end", () => {
    expect(endDay(decide(day, "A", "close", 2000), 4000)).toEqual({
      type: "end_day",
      started_at: 1000,
      decisions: [{ client: "A", decision: "close", at: 2000 }],
      ended_at: 4000,
    });
  });
});

describe("the clock", () => {
  it("gives a day two minutes from its start", () => {
    expect(endsAt(day)).toBe(121_000);
  });

  it("counts down in whole seconds, and stops at nothing", () => {
    expect(clock(120_000)).toBe("2:00");
    expect(clock(119_001)).toBe("2:00");
    expect(clock(119_000)).toBe("1:59");
    expect(clock(9_000)).toBe("0:09");
    expect(clock(1)).toBe("0:01");
    expect(clock(0)).toBe("0:00");
    expect(clock(-5_000)).toBe("0:00");
  });
});

describe("the day kept on the device", () => {
  it("is there after a refresh, until it's cleared", () => {
    const storage = memoryStorage();
    dayStore(storage).save(view(2), day);
    expect(dayStore(storage).load(view(2))).toEqual(day);
    dayStore(storage).clear(view(2));
    expect(dayStore(storage).load(view(2))).toBeNull();
    expect(storage.items.size).toBe(0);
  });

  it("keeps a day being sent, with its key", () => {
    const storage = memoryStorage();
    const sending = { gameId: "g-1", idempotencyKey: "key-1" } as Intent;
    dayStore(storage).save(view(2), { ...day, sending });
    expect(dayStore(storage).load(view(2))?.sending?.idempotencyKey).toBe("key-1");
  });

  it("isn't another game's, or a day the game has moved past", () => {
    const storage = memoryStorage();
    dayStore(storage).save(view(2), day);
    expect(dayStore(storage).load(view(2, "g-2"))).toBeNull();
    expect(dayStore(storage).load(view(3))).toBeNull();
  });
});
