import { type MouseEvent, type ReactNode, useEffect, useRef, useState } from "react";
import type { ClientView } from "../api/generated/ClientView";
import type { Decision } from "../api/generated/Decision";
import type { GameView } from "../api/generated/GameView";
import type { GuideStep } from "../api/generated/GuideStep";
import type { PlayingStatus } from "./DayLine";
import { DayView } from "./DayView";
import { DecisionBar } from "./DecisionBar";
import { LitContext, litParts } from "./lit";
import { News } from "./News";

/** What stays in reach while the page is dimmed: the lit parts, the coach, pop-ups, and the way out
 * and to help. */
const REACHABLE = "[data-lit], .dock, dialog, .app-bar, .case-line";

/** One client in guided practice (DESIGN.md §6.10), a step at a time: their page with the step's
 * parts lit and the rest dimmed, and the coach at the bottom, who first says what the last decision
 * did. The coach's button or a lit part moves on; the last step lights the decision it asks for. */
export function Practice({
  view,
  status,
  client,
  steps,
  onDecide,
  pending,
  problems,
}: {
  view: GameView;
  status: PlayingStatus;
  client: ClientView;
  steps: GuideStep[];
  onDecide: (decision: Decision) => void;
  pending: boolean;
  problems: ReactNode;
}) {
  const [at, setAt] = useState(0);
  const dock = useRef<HTMLDivElement>(null);
  const step = steps[at]!;
  const goOn = () => setAt(at + 1);
  useEffect(() => showParts(litParts(step)), [step]);
  // Tab can't reach what's dimmed either: focus that lands there goes to the button to press.
  useEffect(() => {
    const guard = (e: FocusEvent) => {
      if (e.target instanceof Element && !e.target.closest(REACHABLE))
        dock.current?.querySelector<HTMLButtonElement>("button:enabled")?.focus();
    };
    document.addEventListener("focusin", guard);
    return () => document.removeEventListener("focusin", guard);
  }, []);
  // A lit part moves on wherever it's pressed, instead of doing what it does in a ranked case. A
  // decision is made on its own button only.
  const press = (e: MouseEvent) => {
    if (!(e.target instanceof Element) || !e.target.closest("[data-lit]")) return;
    e.preventDefault();
    e.stopPropagation();
    if (step.decision === null) goOn();
  };
  return (
    <LitContext.Provider value={litParts(step)}>
      <div className="practice" onClickCapture={press}>
        <DayView view={view} status={status} client={client} day={step.through_day} />
      </div>
      <div className="dim" />
      <div className="dock" ref={dock}>
        <section className="coach" aria-label="Guided practice">
          <div aria-live="polite">
            {at === 0 && <News news={view.news} />}
            {steps.length > 1 && (
              <p className="progress">
                Step {at + 1} of {steps.length}
              </p>
            )}
            <h3>{step.title}</h3>
            {step.text.map((paragraph) => (
              <p key={paragraph}>{paragraph}</p>
            ))}
            {step.question !== null && <p className="question">{step.question}</p>}
          </div>
          {problems}
          {step.decision === null && <button onClick={goOn}>{step.button}</button>}
        </section>
        {step.decision !== null && (
          <DecisionBar
            canReport={status.can_report}
            onDecide={onDecide}
            pending={pending}
            asks={step.decision}
          />
        )}
      </div>
    </LitContext.Provider>
  );
}

/** Opens every fold a lit part sits in or has, and brings the first part named into view. The
 * folds close again when the step is over. */
function showParts(parts: string[]): () => void {
  const lit = [...document.querySelectorAll("[data-lit]")];
  const folds = lit.flatMap((el) => [...foldsAround(el), ...el.querySelectorAll(":scope > details")]);
  const opened = folds.filter((d): d is HTMLDetailsElement => d instanceof HTMLDetailsElement && !d.open);
  for (const fold of opened) fold.open = true;
  const first = lit.find((el) => el.getAttribute("data-lit") === parts[0]);
  // The graph is taller than a phone, and what it shows is in its middle.
  const block = parts[0] === "graph" ? "center" : "start";
  if (first) first.scrollIntoView({ block, behavior: scrolling() });
  else scrollTo({ top: 0, behavior: scrolling() });
  return () => {
    for (const fold of opened) fold.open = false;
  };
}

function foldsAround(el: Element): Element[] {
  const fold = el.parentElement?.closest("details");
  return fold ? [fold, ...foldsAround(fold)] : [];
}

const scrolling = (): ScrollBehavior =>
  matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth";
