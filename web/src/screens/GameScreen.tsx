import { Fragment, useLayoutEffect } from "react";
import { api } from "../api";
import type { GameId } from "../api/generated/GameId";
import type { GameView } from "../api/generated/GameView";
import { reportedToday } from "../game/day";
import { DayLine } from "../game/DayLine";
import { DaySending } from "../game/DaySending";
import { DayStart } from "../game/DayStart";
import { DayView } from "../game/DayView";
import { DecisionBar } from "../game/DecisionBar";
import { GiveUp } from "../game/GiveUp";
import { Practice } from "../game/Practice";
import { Problems } from "../game/Problems";
import { Verdict } from "../game/Verdict";
import { useDay } from "../game/useDay";
import type { Go } from "../route";
import { LoadError } from "./LoadError";
import { useLoaded } from "./useLoaded";

/** Loads the game from the server (this is also the resume), then shows its latest view. */
export function GameScreen({ gameId, onOpen }: { gameId: GameId; onOpen: Go }) {
  const game = useLoaded(() => api.getGame(gameId));
  if (game.error !== null) return <LoadError cause={game.cause} gameId={gameId} onOpen={onOpen} />;
  if (game.value === null) return <main>Loading…</main>;
  return <Playing view={game.value} onView={game.set} onOpen={onOpen} />;
}

/** A day to start, the client in front, the day being sent, or the verdict. Each starts at its top,
 * afresh. */
function Playing({
  view,
  onView,
  onOpen,
}: {
  view: GameView;
  onView: (view: GameView) => void;
  onOpen: Go;
}) {
  const { day, deadline, timeUpOn, action, start, decide, giveUp, resend } = useDay(view, onView, (r) =>
    onOpen(r.route, { replace: true, notice: r.notice }),
  );
  const seen = day?.decisions.length ?? 0;
  const shown = `${view.version}-${day === null ? "start" : seen}`;
  // Before practice's own effect, which brings a client's first lit part into view.
  useLayoutEffect(() => {
    scrollTo(0, 0);
  }, [shown]);
  const { status, guide } = view;
  const problems = <Problems action={action} />;
  if (status.state === "ended") return <Verdict view={view} status={status} notice={problems} />;
  const leave = guide === null && <GiveUp onGiveUp={giveUp} pending={action.pending} />;
  if (day === null)
    return (
      <DayStart
        key={shown}
        view={view}
        status={status}
        timeUpOn={timeUpOn}
        onStart={start}
        problems={problems}
        giveUp={leave}
      />
    );
  const front = view.queue[seen];
  if (front === undefined)
    return (
      <DaySending
        view={view}
        status={status}
        stuck={action.problem !== null}
        pending={action.pending}
        onResend={resend}
      />
    );
  const reported = reportedToday(day);
  const page = {
    view,
    today: status.day,
    front,
    line: (
      <DayLine
        status={status}
        deadline={deadline}
        waiting={view.queue.length - seen - 1}
        reported={reported}
      />
    ),
  };
  if (guide !== null)
    return (
      <Practice
        key={shown}
        {...page}
        steps={guide.filter((step) => step.client === front.client.id)}
        onDecide={decide}
      />
    );
  return (
    <Fragment key={shown}>
      <DayView {...page} footer={leave} />
      <div className="dock">
        {problems}
        <DecisionBar canReport={!reported} onDecide={decide} />
      </div>
    </Fragment>
  );
}
