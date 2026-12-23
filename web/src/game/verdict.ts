import type { GameView } from "../api/generated/GameView";
import type { SarView } from "../api/generated/SarView";
import { formatTime } from "../format";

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
