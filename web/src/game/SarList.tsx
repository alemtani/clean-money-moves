import type { DecoyNote } from "../api/generated/DecoyNote";
import type { GameView } from "../api/generated/GameView";
import type { SarView } from "../api/generated/SarView";
import { clientName } from "./clients";

/** "Your SARs": each SAR's day, client, result and reason, in order; the view gives the names. A
 * debrief SAR may carry its decoy's note, shown as sent. */
export function SarList({
  view,
  sars,
}: {
  view: GameView;
  sars: Array<SarView & { decoy?: DecoyNote | null }>;
}) {
  return (
    <>
      <h3 id="your-sars">Your SARs</h3>
      {sars.length === 0 ? (
        <p>You filed no SARs.</p>
      ) : (
        <ol aria-labelledby="your-sars">
          {sars.map((s) => (
            <li key={s.index}>
              <p>
                Day {s.day} · {clientName(view, s.client)} ·{" "}
                {s.result === "launderer" ? "Right" : "Wrong"}
              </p>
              <p>“{s.reason}”</p>
              {s.decoy && (
                <>
                  <p>Looked suspicious: {s.decoy.misconception}</p>
                  <p>Not a red flag here: {s.decoy.explanation}</p>
                </>
              )}
            </li>
          ))}
        </ol>
      )}
    </>
  );
}
