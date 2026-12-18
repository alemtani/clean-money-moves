import type { ReactNode } from "react";
import type { GameView } from "../api/generated/GameView";
import { CaseLine } from "./CaseLine";
import type { VerdictLine } from "../api/generated/VerdictLine";
import { routeHash } from "../route";
import { ResolvedList } from "./ResolvedList";
import { SarList } from "./SarList";
import { clientName } from "./clients";
import { endingSar, nearMiss } from "./verdict";

/** The verdict screen of an ended game: what the SAR that ended it found, if one did, the verdict
 * line, the near miss on a last-day catch, the SARs and the resolved
 * clients, then the way to the debrief. `notice` says why this tab landed here, if its last
 * action wasn't applied. */
export function Verdict({
  view,
  verdict,
  notice,
}: {
  view: GameView;
  verdict: VerdictLine;
  notice?: ReactNode;
}) {
  const sar = endingSar(view);
  const close = nearMiss(view);
  return (
    <main>
      <CaseLine header={view.case} />
      {notice}
      {sar !== null && (
        <p role="status" className={sar.result === "innocent" ? "banner" : "banner right"}>
          Your SAR on {clientName(view, sar.client)}{" "}
          {sar.result === "innocent" ? "came back clean." : "came back: they're the launderer."}
        </p>
      )}
      <h2>{verdict.text}</h2>
      {verdict.gloss !== null && <p>{verdict.gloss}</p>}
      {close !== null && <p>{close}</p>}
      <SarList view={view} sars={view.sars} />
      <ResolvedList view={view} />
      <p>
        <a href={routeHash({ screen: "debrief", gameId: view.game_id })}>See the debrief</a>
      </p>
    </main>
  );
}
