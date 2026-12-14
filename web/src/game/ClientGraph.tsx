import { useState, useSyncExternalStore } from "react";
import type { ClientView } from "../api/generated/ClientView";
import type { GameView } from "../api/generated/GameView";
import { COMPACT, FULL } from "../graph/layout";
import { type GraphSelection, LayeredGraph } from "../graph/LayeredGraph";
import { clientGraph } from "./counterparties";

const PHONE = "(max-width: 640px)";

/** The client's counterparty graph through day `day`, and a card with the details of the box or
 * edge tapped. On a phone the edges carry no labels: the card is where they're read. */
export function ClientGraph({
  view,
  client,
  day,
}: {
  view: GameView;
  client: ClientView;
  day: number;
}) {
  const phone = useMedia(PHONE);
  const [selected, setSelected] = useState<GraphSelection>(null);
  const { input, details } = clientGraph(view, client, day);
  const detail = selected && details.get(selected.id);
  return (
    <section className="graph-panel" aria-labelledby="graph-title">
      <h4 id="graph-title">Counterparty graph · through day {day}</h4>
      <p className="graph-legend">
        NEW first seen today · muted: not active today · line width ∝ USD · senders ← client →
        recipients · both ways underneath
      </p>
      <LayeredGraph
        input={input}
        metrics={phone ? COMPACT : FULL}
        title={`Counterparty graph of ${client.name} through day ${day}`}
        selected={selected}
        onSelect={setSelected}
      />
      <section className={`graph-card${detail ? " selected" : ""}`} aria-label="Details">
        {detail ? (
          <>
            <h5>{detail.heading}</h5>
            <p>
              <strong>{detail.title}</strong>
            </p>
            {detail.lines.map((line, i) => (
              <p key={i}>{line}</p>
            ))}
          </>
        ) : (
          <p>Tap a box or a line for its details.</p>
        )}
      </section>
    </section>
  );
}

function useMedia(query: string): boolean {
  return useSyncExternalStore(
    (changed) => {
      const list = window.matchMedia(query);
      list.addEventListener("change", changed);
      return () => list.removeEventListener("change", changed);
    },
    () => window.matchMedia(query).matches,
  );
}
