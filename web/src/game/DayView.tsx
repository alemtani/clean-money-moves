import { type ReactNode, useState } from "react";
import type { GameView } from "../api/generated/GameView";
import type { QueuedClient } from "../api/generated/QueuedClient";
import { CaseLine } from "./CaseLine";
import { ClientPage } from "./ClientPage";
import { DayWindowControl } from "./DayWindowControl";

/** The client in front of the player: the day on top, what was decided on them before, and their
 * page, on any day so far. `day` holds it on one day, for guided practice; the player moves it
 * otherwise. `line` is the day on top, and `footer` goes under the client. */
export function DayView({
  view,
  today,
  front,
  line,
  footer,
  day,
}: {
  view: GameView;
  today: number;
  front: QueuedClient;
  line: ReactNode;
  footer?: ReactNode;
  day?: number;
}) {
  // The day window is view state: it moves what the page shows, not the game.
  const [chosen, setChosen] = useState(today);
  const through = day ?? chosen;
  return (
    <main className="with-dock">
      <CaseLine header={view.case} backToPractice={view.guide === null} />
      {line}
      {front.past.map((line) => (
        <p key={line} className="past">
          {line}
        </p>
      ))}
      <DayWindowControl
        days={front.facts.days}
        through={through}
        today={today}
        onChange={setChosen}
      />
      <ClientPage view={{ ...front, case: view.case }} client={front.client} through={through} />
      {footer}
    </main>
  );
}
