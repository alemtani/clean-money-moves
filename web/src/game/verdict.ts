import type { GameView } from "../api/generated/GameView";
import type { Outcome } from "../api/generated/Outcome";
import type { SarView } from "../api/generated/SarView";
import { formatTime } from "../format";

/** What each ending says, the same in every case: a headline and the line under it. */
export const ENDINGS: Record<Outcome, { headline: string; detail: string }> = {
  caught: {
    headline: "You caught the launderer",
    detail: "Your report went in before the money got away.",
  },
  closed_launderer: {
    headline: "You cleared the launderer",
    detail: "You closed their case without a report, and the money got away.",
  },
  out_of_sars: {
    headline: "You're out of reports",
    detail: "Both went to innocent clients, and the launderer got away.",
  },
  money_gone: {
    headline: "The money's gone",
    detail: "The launderer cashed out before you reported them.",
  },
  gave_up: {
    headline: "You gave up",
    detail: "The case is closed, and the launderer got away.",
  },
};

/** The SAR that ended the game, if one did: the last SAR, filed on the game's last day. Its
 * result would have come the next morning, so the verdict screen is the only place it shows. */
export function endingSar(view: GameView): SarView | null {
  if (view.status.state !== "ended") return null;
  const last = view.sars.at(-1);
  return last !== undefined && last.day === view.status.last_day ? last : null;
}

/** The near miss (DESIGN.md §2.1), when the server sends the cash-out's time: a catch on the last
 * day of play. */
export function nearMiss(view: GameView): string | null {
  if (view.status.state !== "ended" || view.status.due_out === null) return null;
  const { last_day, due_out } = view.status;
  return (
    `Your SAR went in at close of business on day ${last_day}. ` +
    `The last payment was due out at ${formatTime(due_out)}.`
  );
}
