import type { GameView } from "../api/generated/GameView";
import type { SarView } from "../api/generated/SarView";
import { clientName } from "./clients";

/** "Your SARs": each SAR's day, client, result and reason, in order; the view gives the names. */
export function SarList({
  view,
  sars,
}: {
  view: GameView;
  sars: SarView[];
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
            </li>
          ))}
        </ol>
      )}
    </>
  );
}
