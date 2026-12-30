import type { Bracket } from "../api/generated/Bracket";
import type { BracketRow } from "../api/generated/BracketRow";
import type { ClientId } from "../api/generated/ClientId";
import type { ClientPoints } from "../api/generated/ClientPoints";
import type { GameView } from "../api/generated/GameView";
import type { Grading } from "../api/generated/Grading";
import type { Score } from "../api/generated/Score";

// How the debrief shows the score the server sends (PRD §3.6): the bracket, each client's points
// beside how they were decided and the reason given, and the total.

/** Points as the debrief writes them: at most two decimals, no trailing zeros. */
export function num(n: number): string {
  return String(Math.round(n * 100) / 100);
}

const ORDINALS = ["1st", "2nd", "3rd"];

/** "2nd attempt, day 4", or "Not caught". */
export function bracketName(bracket: Bracket): string {
  if (bracket.kind === "not_caught") return "Not caught";
  const attempt = ORDINALS[bracket.attempt - 1] ?? `${bracket.attempt}th`;
  return `${attempt} attempt, day ${bracket.day}`;
}

/** The points a bracket spans: "100–199". */
export function bracketRange(row: BracketRow): string {
  return `${row.floor}–${row.floor + 99}`;
}

/** How the client was decided and what they turned out to be. */
export function pointsRule(c: ClientPoints): string {
  switch (c.rule) {
    case "closed_innocent":
      return `Closed on day ${c.day}, innocent`;
    case "open_innocent":
      return "Still open at the end, innocent: half points";
    case "sar_on_innocent":
      return `SAR on day ${c.day}, innocent`;
    case "caught":
      return `SAR on day ${c.day} caught them`;
    case "closed_launderer":
      return `Closed on day ${c.day}, the launderer`;
    case "launderer_open":
      return "Never reported, the launderer";
  }
}

/** How much credit the reason on a graded decision got, or `null` where none was graded. */
export function creditLine(c: ClientPoints): string | null {
  if (!("credit" in c)) return null;
  const credit = c.credit === 1 ? "Full" : c.credit === 0 ? "No" : "Half";
  return `${credit} credit for this reason`;
}

/** The reason the player gave when they decided on `client`, or `null` if they never did. */
export function reasonFor(view: GameView, client: ClientId): string | null {
  const decided = [...view.resolved, ...view.sars].find((d) => d.client === client);
  return decided?.reason ?? null;
}

/** The score once grading has stored it, or `null` while it's pending or failed. */
export function gradedScore(grading: Grading): Score | null {
  return grading.status === "ready" || grading.status === "not_needed" ? grading.score : null;
}
