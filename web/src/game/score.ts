import type { Bracket } from "../api/generated/Bracket";
import type { BracketRow } from "../api/generated/BracketRow";
import type { Score } from "../api/generated/Score";
import { count } from "../format";

// How the debrief shows the score the server sends (PRD §3.6): the bracket, the alerts closed in it
// and the total.

const ORDINALS = ["1st", "2nd", "3rd"];

/** "2nd report, day 4", or "Not caught". */
export function bracketName(bracket: Bracket): string {
  if (bracket.kind === "not_caught") return "Not caught";
  const attempt = ORDINALS[bracket.attempt - 1] ?? `${bracket.attempt}th`;
  return `${attempt} report, day ${bracket.day}`;
}

/** The points a bracket spans: "100–199". */
export function bracketRange(row: BracketRow): string {
  return `${row.floor}–${row.floor + 99}`;
}

/** How the alerts closed made the points within the bracket. */
export function closedLine(score: Score): string {
  const { alerts_closed: closed, alerts_came_up: cameUp, bracket, total } = score;
  if (cameUp === 0) return "No alerts came up to close.";
  return `You closed ${closed} of the ${count(cameUp, "alert")} that came up: ${total - bracket.floor} of 99 points.`;
}
