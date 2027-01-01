import { useEffect, useState } from "react";
import { api } from "../api";
import type { Decision } from "../api/generated/Decision";
import type { GameView } from "../api/generated/GameView";
import type { Redirect } from "../screens/redirect";
import { type DayPlay, dayStore, decide, endDay } from "./day";
import { useAction } from "./useAction";

/** How long until a day that didn't get through is sent again. */
const RESEND_MS = 5000;

/** The game's day on this device: starting it, deciding on each client, and sending it when
 * everyone is decided, as many times as it takes. `day` is `null` until the player starts it. */
export function useDay(
  view: GameView,
  onView: (view: GameView) => void,
  onRedirect: (redirect: Redirect) => void,
) {
  const [day, setDay] = useState(() => dayStore().load(view));
  // Any answer settles the day: it was applied, another tab's was, or the rules refused it and it
  // starts again.
  const settle = (next: GameView) => {
    dayStore().clear(view);
    setDay(null);
    onView(next);
  };
  const action = useAction(view, settle, onRedirect);
  const keep = (next: DayPlay) => {
    dayStore().save(view, next);
    setDay(next);
  };

  // One that was over before a refresh is sent again too.
  const sending = day?.sending ?? null;
  const resend = () => {
    if (sending !== null) action.send(sending);
  };
  useEffect(resend, [sending]);

  const stuck = sending !== null && action.problem !== null;
  useEffect(() => {
    if (!stuck) return;
    const timer = setInterval(resend, RESEND_MS);
    addEventListener("online", resend);
    return () => {
      clearInterval(timer);
      removeEventListener("online", resend);
    };
  }, [stuck]);

  return {
    day,
    action,
    resend,
    start: () => {
      action.clearProblem();
      // Another tab may have started it already: then it's that day, as far as it got.
      const started = dayStore().load(view);
      const { version } = view;
      keep(started ?? { version, startedAt: Date.now(), decisions: [], sending: null });
    },
    decide: (decision: Decision) => {
      if (day === null || sending !== null) return;
      const { client } = view.queue[day.decisions.length]!;
      const next = decide(day, client.id, decision, Date.now());
      const over = next.decisions.length === view.queue.length;
      keep(over ? { ...next, sending: api.intend(view, endDay(next, Date.now())) } : next);
    },
    giveUp: () => action.send(api.intend(view, { type: "give_up" })),
  };
}
