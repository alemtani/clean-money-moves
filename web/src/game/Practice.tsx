import { type MouseEvent, type ReactNode, useEffect, useRef, useState } from "react";
import type { Decision } from "../api/generated/Decision";
import type { GameView } from "../api/generated/GameView";
import type { GuideStep } from "../api/generated/GuideStep";
import { DayView } from "./DayView";
import { DecisionForm } from "./DecisionForm";
import { batch, EDD } from "./decisions";
import { choicesBy, openClient } from "./guide";
import { LitContext, litParts } from "./lit";

/** What stays in reach while the page is dimmed: the lit parts, the coach, pop-ups, and the way out
 * and to help. */
const REACHABLE = "[data-lit], .coach, dialog, .app-bar, .case-line";

/** One day of guided practice (DESIGN.md §6.10), a step at a time: the day view with the step's
 * parts lit and the rest dimmed, and the coach at the bottom. The coach's button or a lit part
 * moves on; the last step ends the day with the decisions its steps made. */
export function Practice({
  view,
  steps,
  onEndDay,
  pending,
  problems,
}: {
  view: GameView;
  steps: GuideStep[];
  onEndDay: (decisions: Decision[]) => void;
  pending: boolean;
  problems: ReactNode;
}) {
  const [at, setAt] = useState(0);
  const next = useRef<HTMLButtonElement>(null);
  const step = steps[at]!;
  const parts = litParts(step);
  const choices = choicesBy(steps, at);
  const goOn = () => {
    if (at + 1 < steps.length) setAt(at + 1);
    else onEndDay(batch(view, choices));
  };
  useEffect(() => showParts(litParts(step)), [step]);
  // Tab can't reach what's dimmed either: focus that lands there goes to the coach.
  useEffect(() => {
    const guard = (e: FocusEvent) => {
      if (e.target instanceof Element && !e.target.closest(REACHABLE)) next.current?.focus();
    };
    document.addEventListener("focusin", guard);
    return () => document.removeEventListener("focusin", guard);
  }, []);
  // A lit part moves on wherever it's pressed, instead of doing what it does in a ranked case.
  const press = (e: MouseEvent) => {
    if (!(e.target instanceof Element) || !e.target.closest("[data-lit]")) return;
    e.preventDefault();
    e.stopPropagation();
    if (!pending) goOn();
  };
  const marks = Object.fromEntries(
    batch(view, choices).map((d) => [d.client, d.decision === "sar" ? "Report" : "Close"]),
  );
  return (
    <LitContext.Provider value={parts}>
      <div className="practice" onClickCapture={press}>
        <DayView
          view={view}
          actions={null}
          decision={(client) => (
            <div data-lit={parts.includes("decision") ? "decision" : undefined}>
              <DecisionForm
                key={client.id}
                client={client}
                choice={choices[client.id] ?? EDD}
                onChoice={() => undefined}
                sarElsewhere={null}
                filled
              />
            </div>
          )}
          marks={marks}
          open={openClient(steps, at)}
          onOpen={() => undefined}
          day={step.through_day}
        />
      </div>
      <div className="dim" />
      <section className="coach" aria-label="Guided practice">
        <div aria-live="polite">
          <p className="progress">
            Step {at + 1} of {steps.length}
          </p>
          <h3>{step.title}</h3>
          {step.text.map((paragraph) => (
            <p key={paragraph}>{paragraph}</p>
          ))}
          {step.question !== null && <p className="question">{step.question}</p>}
        </div>
        {problems}
        <button ref={next} onClick={goOn} disabled={pending}>
          {step.button}
        </button>
      </section>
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
