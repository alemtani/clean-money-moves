import type { ReactNode } from "react";
import type { GameView } from "../api/generated/GameView";
import { count } from "../format";
import { CaseLine } from "./CaseLine";
import { DayLine, type PlayingStatus } from "./DayLine";
import { News } from "./News";

/** A day before it starts: what happened since the last decision, how many clients are waiting, and
 * the button that calls in the first. */
export function DayStart({
  view,
  status,
  onStart,
  pending,
  problems,
  giveUp,
}: {
  view: GameView;
  status: PlayingStatus;
  onStart: () => void;
  pending: boolean;
  problems: ReactNode;
  giveUp: ReactNode;
}) {
  return (
    <main>
      <CaseLine header={view.case} begun={view.version > 0} backToPractice={view.guide === null} />
      <News news={view.news} />
      <DayLine status={status} />
      <p>
        {count(status.waiting, "client")} {status.waiting === 1 ? "is" : "are"} waiting to see you.
      </p>
      {problems}
      <div className="inline-row">
        <button onClick={onStart} disabled={pending}>
          Start day {status.day}
        </button>
        {giveUp}
      </div>
    </main>
  );
}
