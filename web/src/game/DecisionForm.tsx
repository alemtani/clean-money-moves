import type { ClientView } from "../api/generated/ClientView";
import { type Choice, EDD, REASON_MAX } from "./decisions";
import { Hint } from "./Hint";

const KINDS: Array<{ kind: Choice["kind"]; label: string }> = [
  { kind: "edd", label: "Keep watching" },
  { kind: "close", label: "Close" },
  { kind: "sar", label: "Report" },
];

/** What an empty reason box asks. */
const PROMPT = { close: "What matches their card?", sar: "What looks wrong?" };

/** One open client's decision for the day: Keep watching (EDD, the default), Close or Report (SAR), the last two with a
 * reason, capped at 500 with a counter. `sarElsewhere` names the client that already has today's
 * SAR, if another one has: one SAR a day. Nothing is sent until End day. */
export function DecisionForm({
  client,
  choice,
  onChoice,
  sarElsewhere,
}: {
  client: ClientView;
  choice: Choice;
  onChoice: (choice: Choice) => void;
  sarElsewhere: string | null;
}) {
  // The reason is kept while switching between Close and SAR.
  const reason = choice.kind === "edd" ? "" : choice.reason;
  const pick = (kind: Choice["kind"]) =>
    onChoice(kind === "edd" ? EDD : { kind, reason: choice.kind === "edd" ? "" : choice.reason });
  const reasonId = `reason-${client.id}`;
  return (
    <fieldset className="decision">
      <legend>Your decision on {client.name}</legend>
      <div className="choices" role="radiogroup" aria-label={`Decision on ${client.name}`}>
        {KINDS.map(({ kind, label }) => (
          <label key={kind}>
            <input
              type="radio"
              name={`decision-${client.id}`}
              value={kind}
              checked={choice.kind === kind}
              disabled={kind === "sar" && sarElsewhere !== null}
              onChange={() => pick(kind)}
            />
            {label}
          </label>
        ))}
      </div>
      <Hint of={["edd", "close", "sar"]} />
      {sarElsewhere !== null && (
        <p className="hint">One report per day: today's is on {sarElsewhere}.</p>
      )}
      {choice.kind !== "edd" && (
        <>
          <label htmlFor={reasonId}>Why {choice.kind === "sar" ? "report" : "close"}</label>
          <textarea
            id={reasonId}
            rows={3}
            maxLength={REASON_MAX}
            placeholder={PROMPT[choice.kind]}
            value={reason}
            onChange={(e) => onChoice({ kind: choice.kind, reason: e.target.value })}
          />
          <span className="counter">
            {reason.length}/{REASON_MAX}
          </span>
        </>
      )}
    </fieldset>
  );
}
