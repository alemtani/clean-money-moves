import { useEffect, useState } from "react";
import { api } from "../api";
import type { Decision } from "../api/generated/Decision";
import type { GameView } from "../api/generated/GameView";
import type { Redirect } from "../screens/redirect";
import { type DayPlay, dayStore, decide, endDay, endsAt } from "./day";
import { useAction } from "./useAction";

/** How long until a day that didn't get through is sent again. */
const RESEND_MS = 5000;

/** The game's day on this device: starting it, deciding on each client, and sending it when
 * everyone is decided or the time is up, as many times as it takes. `day` is `null` until the
 * player starts it, `deadline` is when its time is up (`null` in practice, which has no clock), and
 * `timeUpOn` is the last day whose time ran out, until the next one starts. */
export function useDay(
  view: GameView,
  onView: (view: GameView) => void,
  onRedirect: (redirect: Redirect) => void,
) {
  const [day, setDay] = useState(() => dayStore().load(view));
  const [timeUpOn, setTimeUpOn] = useState<number | null>(null);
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
  const finish = (played: DayPlay, endedAt: number) =>
    keep({ ...played, sending: api.intend(view, endDay(played, endedAt)) });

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

  const deadline = day === null || view.guide !== null ? null : endsAt(day);
  const timeIsUp = () => {
    if (day === null || sending !== null || deadline === null) return;
    if (view.status.state === "playing") setTimeUpOn(view.status.day);
    // Another tab may have got further than this one, or sent the day already.
    const latest = dayStore().load(view) ?? day;
    if (latest.sending !== null) setDay(latest);
    else finish(latest, deadline);
  };
  useEffect(() => {
    if (deadline === null || sending !== null) return;
    const timer = setTimeout(timeIsUp, deadline - Date.now());
    return () => clearTimeout(timer);
  }, [deadline, day]);

  return {
    day,
    deadline,
    timeUpOn,
    action,
    resend,
    start: () => {
      action.clearProblem();
      setTimeUpOn(null);
      // Another tab may have started it already: then it's that day, as far as it got.
      const started = dayStore().load(view);
      const { version } = view;
      keep(started ?? { version, startedAt: Date.now(), decisions: [], sending: null });
    },
    decide: (decision: Decision) => {
      if (day === null || sending !== null) return;
      // The timer can be late, as in a tab that was in the background.
      if (deadline !== null && Date.now() >= deadline) return timeIsUp();
      const { client } = view.queue[day.decisions.length]!;
      const next = decide(day, client.id, decision, Date.now());
      if (next.decisions.length === view.queue.length) finish(next, Date.now());
      else keep(next);
    },
    giveUp: () => action.send(api.intend(view, { type: "give_up" })),
  };
}
