import { useEffect } from "react";
import { api } from "../api";
import { CaseLine } from "../game/CaseLine";
import type { DebriefView } from "../api/generated/DebriefView";
import type { GameId } from "../api/generated/GameId";
import type { GameView } from "../api/generated/GameView";
import type { Takeaway } from "../api/generated/Takeaway";
import type { Typology } from "../api/generated/Typology";
import { DebriefFlow } from "../game/DebriefFlow";
import { Fold } from "../game/Fold";
import { TxnTable } from "../game/TxnTable";
import { ScoreCard } from "../game/ScoreCard";
import { OtherClients, Trail } from "../game/Trail";
import { type Go, routeHash } from "../route";
import { GRADING_POLL_MS } from "../game/score";
import { LoadError } from "./LoadError";
import { useLoaded } from "./useLoaded";

const TYPOLOGIES: Record<Typology, string> = {
  fan_in: "fan-in",
  fan_out: "fan-out",
  gather_scatter: "gather-scatter",
  scatter_gather: "scatter-gather",
  cycle: "cycle",
  bipartite: "bipartite",
  stack: "stack",
  random: "random",
};

/** The deterministic debrief (PRD §3.9), rendered as the server words it: the result, the trail, the
 * other clients, then the whole scheme for the curious. The game's view names the clients in the
 * score, the graph and the payments. */
export function DebriefScreen({ gameId, onOpen }: { gameId: GameId; onOpen: Go }) {
  const loaded = useLoaded(() => Promise.all([api.getGame(gameId), api.getDebrief(gameId)]));
  // The reasons' grading starts when the game ends; ask again while it's pending.
  const pending = loaded.value?.[1].grading.status === "pending";
  const { set } = loaded;
  useEffect(() => {
    if (!pending) return;
    let live = true;
    const timer = setTimeout(() => {
      api.getDebrief(gameId).then(
        (debrief) => live && set((value) => value && [value[0], debrief]),
        // A failed poll leaves the page as it is; the next opening asks again.
        () => undefined,
      );
    }, GRADING_POLL_MS);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [pending, loaded.value, gameId, set]);
  if (loaded.error !== null)
    return <LoadError cause={loaded.cause} gameId={gameId} onOpen={onOpen} />;
  if (loaded.value === null) return <main>Loading…</main>;
  const [game, debrief] = loaded.value;
  // Names for the debrief's rows: the game's clients, and the debrief's counterparties, which
  // reach the cash-out day.
  const names: GameView = { ...game, counterparties: debrief.counterparties };
  return (
    <main>
      <CaseLine header={game.case} />
      <h1>Debrief</h1>
      <h2>{debrief.verdict.headline}</h2>
      <p>{debrief.verdict.detail}</p>
      <p>{debrief.reveal}</p>
      <ScoreCard view={game} debrief={debrief} />
      <Trail trail={debrief.trail} />
      <OtherClients clients={debrief.others} />
      <DebriefFlow view={names} debrief={debrief} />
      <details className="typology">
        <summary>The pattern: {TYPOLOGIES[debrief.typology]}</summary>
        <p>{debrief.typology_text}</p>
      </details>
      <Fold title="Every payment, if you're curious">
        {() => (
          <TxnTable
            view={names}
            transactions={debrief.launderer_transactions}
            laundering={new Set(debrief.laundering_txns)}
          />
        )}
      </Fold>
      {debrief.takeaways.length > 0 && <Takeaways takeaways={debrief.takeaways} />}
      <p>
        <a href={routeHash({ screen: "cases" })}>
          {debrief.takeaways.length > 0 ? "Try a real case" : "Back to the cases"}
        </a>
      </p>
    </main>
  );
}


/** What to remember, after guided practice. */
function Takeaways({ takeaways }: { takeaways: Takeaway[] }) {
  return (
    <section aria-labelledby="takeaways">
      <h3 id="takeaways">Before you go</h3>
      <ul>
        {takeaways.map((t) => (
          <li key={t.title}>
            <strong>{t.title}</strong>
            <p>{t.text}</p>
          </li>
        ))}
      </ul>
    </section>
  );
}
