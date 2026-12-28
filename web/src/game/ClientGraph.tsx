import { useState } from "react";
import type { ClientView } from "../api/generated/ClientView";
import type { GameView } from "../api/generated/GameView";
import { GraphCard, PHONE, useMedia } from "../graph/GraphCard";
import { FULL, TOUCH } from "../graph/layout";
import { type GraphSelection, LayeredGraph } from "../graph/LayeredGraph";
import { useLit } from "./lit";
import { clientGraph } from "./counterparties";

/** The client's counterparty graph through day `day`, and a card with the details of the edge
 * tapped. On a phone the edges carry no labels: the card is where they're read, and the graph
 * opens centred on the client. */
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
  const lit = useLit();
  const [selected, setSelected] = useState<GraphSelection>(null);
  const { input, details } = clientGraph(view, client, day);
  const detail = selected === null ? null : details.get(selected);
  return (
    <section className="graph-panel" {...lit("graph")} aria-labelledby="graph-title">
      <h4 id="graph-title">Counterparty graph · through day {day}</h4>
      <p className="graph-legend">
        NEW first seen today · muted: not active today · red: singled out by today's alerts ·
        thicker: more money · senders ← client → recipients · both ways underneath
      </p>
      <LayeredGraph
        input={input}
        metrics={phone ? TOUCH : FULL}
        title={`Counterparty graph of ${client.name} through day ${day}`}
        selected={selected}
        onSelect={setSelected}
        centre={client.accounts[0]?.id}
      />
      <GraphCard detail={detail} />
    </section>
  );
}
