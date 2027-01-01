import { Fragment, useLayoutEffect } from "react";
import { api } from "../api";
import type { Decision } from "../api/generated/Decision";
import type { GameId } from "../api/generated/GameId";
import type { GameView } from "../api/generated/GameView";
import { DayStart } from "../game/DayStart";
import { DayView } from "../game/DayView";
import { DecisionBar } from "../game/DecisionBar";
import { GiveUp } from "../game/GiveUp";
import { News } from "../game/News";
import { Practice } from "../game/Practice";
import { Problems } from "../game/Problems";
import { Verdict } from "../game/Verdict";
import { useAction } from "../game/useAction";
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

/** A day to start, the client in front, or the verdict. Each new view starts at its top, afresh. */
function Playing({
  view,
  onView,
  onOpen,
}: {
  view: GameView;
  onView: (view: GameView) => void;
  onOpen: Go;
}) {
  const action = useAction(view, onView, (r) =>
    onOpen(r.route, { replace: true, notice: r.notice }),
  );
  // Before practice's own effect, which brings a client's first lit part into view.
  useLayoutEffect(() => {
    scrollTo(0, 0);
  }, [view.version]);
  const { status, client, version, guide } = view;
  const problems = <Problems action={action} />;
  if (status.state === "ended") return <Verdict view={view} status={status} notice={problems} />;
  const giveUp = guide === null && (
    <GiveUp onGiveUp={() => action.run({ type: "give_up" })} pending={action.pending} />
  );
  if (client === null)
    return (
      <DayStart
        key={version}
        view={view}
        status={status}
        onStart={() => action.run({ type: "start_day" })}
        pending={action.pending}
        problems={problems}
        giveUp={giveUp}
      />
    );
  const shown = { view, status, client };
  const onDecide = (decision: Decision) =>
    action.run({ type: "decide", client: client.id, decision });
  if (guide !== null)
    return (
      <Practice
        key={version}
        {...shown}
        steps={guide}
        onDecide={onDecide}
        pending={action.pending}
        problems={problems}
      />
    );
  return (
    <Fragment key={version}>
      <DayView {...shown} news={<News news={view.news} />} footer={giveUp} />
      <div className="dock">
        {problems}
        <DecisionBar
          canReport={status.can_report}
          onDecide={onDecide}
          pending={action.pending}
        />
      </div>
    </Fragment>
  );
}
