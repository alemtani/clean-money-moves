import { useRef, useState } from "react";
import { api } from "../api";
import { type Intent, NetworkFailure } from "../api/client";
import type { Action } from "../api/generated/Action";
import type { GameView } from "../api/generated/GameView";
import { type Redirect, redirectFor } from "../screens/redirect";
import { errorMessage } from "../screens/useLoaded";

export type ActionProblem =
  /** `422`: the rules refused it, for this reason. */
  | { kind: "refused"; reason: string }
  /** No response came back; `retry` resubmits the same intent. */
  | { kind: "network" }
  /** `412`: another tab moved the game on first. Redrawn as now; this action wasn't applied. */
  | { kind: "stale"; action: Action }
  /** Any other error response. Shown, not retried. */
  | { kind: "failed"; message: string };

/** Sends one intent at a time. Every answer hands back the view to redraw from: the new one, or the
 * same after a refusal. A game that's gone (`404`) goes to `onRedirect` instead of showing a
 * problem. */
export function useAction(
  view: GameView,
  onView: (view: GameView) => void,
  onRedirect: (redirect: Redirect) => void,
) {
  const [pending, setPending] = useState(false);
  const [problem, setProblem] = useState<ActionProblem | null>(null);
  const inFlight = useRef(false);
  const lastIntent = useRef<Intent | null>(null);

  async function submit(intent: Intent) {
    // A second tap before the first answer is ignored, not a second intent.
    if (inFlight.current) return;
    inFlight.current = true;
    // One sent again keeps its problem until there's an answer.
    if (intent !== lastIntent.current) setProblem(null);
    lastIntent.current = intent;
    setPending(true);
    try {
      const result = await api.submit(intent);
      if (result.kind === "refused") {
        setProblem({ kind: "refused", reason: result.reason });
        onView(view);
      } else {
        setProblem(result.kind === "stale" ? { kind: "stale", action: intent.action } : null);
        onView(result.view);
      }
    } catch (e) {
      const redirect = redirectFor(e, intent.gameId);
      if (redirect !== null) return onRedirect(redirect);
      setProblem(
        e instanceof NetworkFailure
          ? { kind: "network" }
          : { kind: "failed", message: errorMessage(e) },
      );
    } finally {
      inFlight.current = false;
      setPending(false);
    }
  }

  return {
    pending,
    problem,
    send: (intent: Intent) => void submit(intent),
    clearProblem: () => setProblem(null),
    retry: () => {
      if (lastIntent.current !== null) void submit(lastIntent.current);
    },
  };
}
