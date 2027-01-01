import type { ReactNode } from "react";
import type { GameView } from "../api/generated/GameView";
import type { Status } from "../api/generated/Status";
import { routeHash } from "../route";
import { CaseLine } from "./CaseLine";

/** The verdict screen of an ended game: how it ended, the near miss on a last-day catch, then the
 * way to the debrief. `notice` says why this tab landed here, if its last action wasn't applied. */
export function Verdict({
  view,
  status,
  notice,
}: {
  view: GameView;
  status: Extract<Status, { state: "ended" }>;
  notice?: ReactNode;
}) {
  return (
    <main>
      <CaseLine header={view.case} />
      {notice}
      <h2>{status.verdict.headline}</h2>
      <p>{status.verdict.detail}</p>
      {status.near_miss !== null && <p>{status.near_miss}</p>}
      <p>
        <a href={routeHash({ screen: "debrief", gameId: view.game_id })}>See the debrief</a>
      </p>
    </main>
  );
}
