// The day being played. It runs on the device, so no client waits for the network: the decisions are
// kept here, with their times, and sent together when the day is over (DESIGN.md §6.1).
import type { Intent } from "../api/client";
import type { Action } from "../api/generated/Action";
import type { ClientId } from "../api/generated/ClientId";
import type { DayDecision } from "../api/generated/DayDecision";
import type { Decision } from "../api/generated/Decision";
import type { GameView } from "../api/generated/GameView";

export interface DayPlay {
  /** The game's version the day is played on. */
  version: number;
  startedAt: number;
  decisions: DayDecision[];
  /** The whole day, once it's over: sent, with the same key, until it gets through. */
  sending: Intent | null;
}

/** How long a day is, outside practice (PRD §3.2). */
const DAY_MS = 2 * 60 * 1000;

/** When the day's time is up. */
export function endsAt(day: DayPlay): number {
  return day.startedAt + DAY_MS;
}

/** The time left as `m:ss`, rounded up, so it shows 0:00 only once it's gone. */
export function clock(leftMs: number): string {
  const seconds = Math.max(0, Math.ceil(leftMs / 1000));
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
}

export function decide(day: DayPlay, client: ClientId, decision: Decision, at: number): DayPlay {
  return { ...day, decisions: [...day.decisions, { client, decision, at }] };
}

export function reportedToday(day: DayPlay): boolean {
  return day.decisions.some((d) => d.decision === "report");
}

export function endDay(day: DayPlay, endedAt: number): Action {
  return {
    type: "end_day",
    started_at: day.startedAt,
    decisions: day.decisions,
    ended_at: endedAt,
  };
}

/** Where a game's day is kept, so a refresh comes back to the same client. */
export function dayStore(
  storage: Pick<Storage, "getItem" | "setItem" | "removeItem"> = globalThis.localStorage,
) {
  const key = (view: GameView) => `ftml.day.${view.game_id}`;
  return {
    /** The day under way, if it's the one the game is on. */
    load(view: GameView): DayPlay | null {
      const stored = storage.getItem(key(view));
      const day = stored === null ? null : (JSON.parse(stored) as DayPlay);
      return day?.version === view.version ? day : null;
    },
    save(view: GameView, day: DayPlay) {
      storage.setItem(key(view), JSON.stringify(day));
    },
    clear(view: GameView) {
      storage.removeItem(key(view));
    },
  };
}
