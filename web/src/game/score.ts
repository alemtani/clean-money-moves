import type { Bracket } from "../api/generated/Bracket";
import type { BracketRow } from "../api/generated/BracketRow";
import type { ClientPoints } from "../api/generated/ClientPoints";
import type { Grading } from "../api/generated/Grading";
import type { Score } from "../api/generated/Score";

// How the debrief shows the score the server sends (PRD §3.6): the bracket, each client's points
// with the rule that set them, and the total, worked out in the rubric's own symbols.

/** A number as the rubric writes it: at most two decimals, no trailing zeros. */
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

/** What the client's decision was and the rule that scored it, with its numbers: N is the days
 * the player could decide on, r the days left after a close, p the reason's credit. */
export function pointsRule(c: ClientPoints, n: number): string {
  switch (c.rule) {
    case "closed_innocent":
      return (
        `Closed on day ${c.day}, innocent: N + r × (1 + p) ÷ 2 = ` +
        `${n} + ${c.days_left} × (1 + ${num(c.credit)}) ÷ 2`
      );
    case "open_innocent":
      return `Still open at the end, innocent: half points, N = ${n}`;
    case "sar_on_innocent":
      return `SAR on day ${c.day}, innocent: 0`;
    case "caught":
      return `SAR on day ${c.day} caught them: 2N × p = 2 × ${n} × ${num(c.credit)}`;
    case "closed_launderer":
      return `Closed on day ${c.day}, the launderer: 0`;
    case "launderer_open":
      return "Never reported, the launderer: 0";
  }
}

/** The total, worked out: "100 + ⌊99 × 19.2 ÷ 30⌋ = 163". */
export function totalSum(score: Score, bracket: BracketRow): string {
  return `${bracket.floor} + ⌊99 × ${num(score.earned)} ÷ ${num(score.max)}⌋ = ${score.total}`;
}

/** The score once grading has stored it, or `null` while it's pending or failed. */
export function gradedScore(grading: Grading): Score | null {
  return grading.status === "ready" || grading.status === "not_needed" ? grading.score : null;
}

/** How often the debrief asks again while grading is pending (DESIGN.md §6.7: about once a
 * second). A failed round is graded again by the server in its own time, so the debrief stops
 * asking until it's opened again. */
export const GRADING_POLL_MS = 1000;
