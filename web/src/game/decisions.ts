import type { Action } from "../api/generated/Action";
import type { Decision } from "../api/generated/Decision";

/** In the order their buttons stand. */
export const DECISIONS: Decision[] = ["close", "watch", "report"];

export const DECISION: Record<Decision, string> = {
  close: "Close",
  watch: "Keep watching",
  report: "Report",
};

/** What a tab says when its action was refused as stale (`412`): the game moved on elsewhere. */
export function staleNotice(action: Action): string {
  const what = action.type === "end_day" ? "What you decided here" : "Giving up";
  return `This game moved on in another tab. ${what} wasn't applied.`;
}
