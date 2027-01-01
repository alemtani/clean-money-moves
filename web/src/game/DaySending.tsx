import type { GameView } from "../api/generated/GameView";
import { CaseLine } from "./CaseLine";
import { DayLine, type PlayingStatus } from "./DayLine";

/** A day that's over, on its way to the server. It usually shows for a blink; `stuck` without an
 * answer it stays, and the day is sent again until it gets through. */
export function DaySending({
  view,
  status,
  stuck,
  pending,
  onResend,
}: {
  view: GameView;
  status: PlayingStatus;
  stuck: boolean;
  pending: boolean;
  onResend: () => void;
}) {
  return (
    <main>
      <CaseLine header={view.case} backToPractice={view.guide === null} />
      <DayLine status={status} />
      <p>Day {status.day} is over.</p>
      {stuck && (
        <>
          <p role="alert">
            Your decisions haven't gone through yet. They're saved on this device, and we'll keep
            trying.
          </p>
          <button onClick={onResend} disabled={pending}>
            Try now
          </button>
        </>
      )}
    </main>
  );
}
