import { type ReactNode, useState } from "react";
import type { ClientView } from "../api/generated/ClientView";
import type { GameView } from "../api/generated/GameView";
import { CaseLine } from "./CaseLine";
import { ClientPage } from "./ClientPage";
import { DayLine, type PlayingStatus } from "./DayLine";
import { DayWindowControl } from "./DayWindowControl";

/** The client in front of the player: the day on top, what was decided on them before, and their
 * page, on any day so far. `day` holds it on one day, for guided practice; the player moves it
 * otherwise. `news` goes above the client and `footer` under them. */
export function DayView({
  view,
  status,
  client,
  news,
  footer,
  day,
}: {
  view: GameView;
  status: PlayingStatus;
  client: ClientView;
  news?: ReactNode;
  footer?: ReactNode;
  day?: number;
}) {
  // The day window is view state: it moves what the page shows, not the game.
  const [chosen, setChosen] = useState(status.day);
  const through = day ?? chosen;
  return (
    <main className="with-dock">
      <CaseLine header={view.case} backToPractice={view.guide === null} />
      <DayLine status={status} />
      {news}
      {view.past.map((line) => (
        <p key={line} className="past">
          {line}
        </p>
      ))}
      <DayWindowControl
        days={view.facts.days}
        through={through}
        today={status.day}
        onChange={setChosen}
      />
      <ClientPage view={view} client={client} through={through} />
      {footer}
    </main>
  );
}
