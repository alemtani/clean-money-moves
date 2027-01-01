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
  return `This game moved on in another tab. Your "${button(action)}" wasn't applied.`;
}

/** What the button the player pressed reads. */
function button(action: Action): string {
  switch (action.type) {
    case "start_day":
      return "Start day";
    case "decide":
      return DECISION[action.decision];
    case "give_up":
      return "Give up";
  }
}
