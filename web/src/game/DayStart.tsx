import type { ReactNode } from "react";
import type { GameView } from "../api/generated/GameView";
import { count } from "../format";
import { CaseLine } from "./CaseLine";
import { DayLine, type PlayingStatus } from "./DayLine";
import { News } from "./News";

/** A day before it starts: how the last one went, how many clients are waiting, and
 * the button that calls in the first. */
export function DayStart({
  view,
  status,
  onStart,
  problems,
  giveUp,
}: {
  view: GameView;
  status: PlayingStatus;
  onStart: () => void;
  problems: ReactNode;
  giveUp: ReactNode;
}) {
  const waiting = view.queue.length;
  return (
    <main>
      <CaseLine header={view.case} begun={view.version > 0} backToPractice={view.guide === null} />
      <News news={view.news} />
      <DayLine status={status} />
      <p>
        {count(waiting, "client")} {waiting === 1 ? "is" : "are"} waiting to see you.
      </p>
      {problems}
      <div className="inline-row">
        <button onClick={onStart}>
          Start day {status.day}
        </button>
        {giveUp}
      </div>
    </main>
  );
}
