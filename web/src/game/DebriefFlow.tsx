import { useState } from "react";
import type { DebriefView } from "../api/generated/DebriefView";
import type { GameView } from "../api/generated/GameView";
import { GraphCard, PHONE, useMedia } from "../graph/GraphCard";
import { FULL, TOUCH } from "../graph/layout";
import { type GraphSelection, LayeredGraph } from "../graph/LayeredGraph";
import { debriefFlow, flowAt } from "./debriefFlow";

/** How the laundered money moved, hidden hops included (PRD §3.6), with a step-through of the
 * hops in time order and a card with the details of the hop selected. */
export function DebriefFlow({ view, debrief }: { view: GameView; debrief: DebriefView }) {
  const phone = useMedia(PHONE);
  const [at, setAt] = useState(0);
  const [selected, setSelected] = useState<GraphSelection>(null);
  const model = debriefFlow(view, debrief);
  const shown = flowAt(model, at);
  const step = (to: number) => {
    setAt(to);
    setSelected(flowAt(model, to).selected);
  };
  const detail = selected === null ? null : model.details.get(selected);
  return (
    <section className="graph-panel" aria-labelledby="flow-title">
      <h3 id="flow-title">How the money moved</h3>
      <p className="graph-legend">
        <span className="legend-laundering">━ laundering, seen by you</span> ·{" "}
        <span className="legend-hidden">┄ hidden hop at other banks</span> · ① order in time ·{" "}
        <span className="legend-cashout">CASH-OUT</span> the last payment
      </p>
      <LayeredGraph
        input={shown.input}
        metrics={phone ? TOUCH : FULL}
        title="How the money moved"
        selected={selected}
        onSelect={setSelected}
        centre={debrief.flow.nodes.find((n) => n.role === "launderer")?.account}
      />
      <div className="inline-row flow-steps" role="group" aria-label="Replay">
        <button className="secondary" disabled={at === 0} onClick={() => step(at - 1)}>
          ◀ Step
        </button>
        <button
          className="secondary"
          disabled={at === model.hops.length}
          onClick={() => step(at + 1)}
        >
          Step ▶
        </button>
        <span aria-live="polite">{shown.status}</span>
      </div>
      <GraphCard detail={detail} />
    </section>
  );
}
