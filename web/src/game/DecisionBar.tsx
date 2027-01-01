import type { Decision } from "../api/generated/Decision";
import { DECISION, DECISIONS } from "./decisions";

/** The three decisions on the client in front, always in reach at the bottom of the screen. Report
 * is off once one is filed that day. In guided practice only the one it `asks` for works, lit. */
export function DecisionBar({
  canReport,
  onDecide,
  pending,
  asks,
}: {
  canReport: boolean;
  onDecide: (decision: Decision) => void;
  pending: boolean;
  asks?: Decision;
}) {
  const off = (decision: Decision) =>
    asks === undefined ? decision === "report" && !canReport : decision !== asks;
  return (
    <div role="group" aria-label="Your decision" className="decision-bar">
      {DECISIONS.map((decision) => (
        <button
          key={decision}
          className={`secondary ${decision}`}
          data-lit={decision === asks ? "decision" : undefined}
          onClick={() => onDecide(decision)}
          disabled={pending || off(decision)}
        >
          {DECISION[decision]}
        </button>
      ))}
      {!canReport && asks === undefined && (
        <p className="hint">One report a day. You can report again tomorrow.</p>
      )}
    </div>
  );
}
