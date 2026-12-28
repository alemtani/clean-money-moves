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
import { google, signIn, useAccountState } from "../Account";
import { LoadError } from "./LoadError";
import { StartOver } from "./StartOver";
import { useCheckAgain } from "./useCheckAgain";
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
  const { value, set } = loaded;
  useCheckAgain(
    value?.[1].check_again_ms ?? null,
    () => api.getDebrief(gameId),
    (debrief) => set((v) => v && [v[0], debrief]),
  );
  if (loaded.error !== null)
    return <LoadError cause={loaded.cause} gameId={gameId} onOpen={onOpen} />;
  if (value === null) return <main>Loading…</main>;
  const [game, debrief] = value;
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
      <WhatNext gameId={gameId} practised={debrief.takeaways.length > 0} onOpen={onOpen} />
    </main>
  );
}

/** Where to go from here: the cases, or for a guest, signing in for a real one or practice again. */
function WhatNext({
  gameId,
  practised,
  onOpen,
}: {
  gameId: GameId;
  practised: boolean;
  onOpen: Go;
}) {
  const { loading, guest } = useAccountState();
  if (loading) return null;
  if (guest) return <GuestNext gameId={gameId} onOpen={onOpen} />;
  return (
    <p>
      <a href={routeHash({ screen: "cases" })}>
        {practised ? "Try a real case" : "Back to the cases"}
      </a>
    </p>
  );
}

function GuestNext({ gameId, onOpen }: { gameId: GameId; onOpen: Go }) {
  const list = useLoaded(() => api.listCases());
  const app = google;
  const again = list.value?.cases.some((c) => c.game_id === gameId && c.can_start_over);
  // Home starts practice again, now that it has no game.
  const startOver = async () => {
    await api.deleteGame(gameId);
    onOpen({ screen: "cases" }, { replace: true });
  };
  return (
    <div className="inline-row">
      {app !== null && <button onClick={() => signIn(app)}>Sign in to play a real case</button>}
      {again ? (
        <StartOver label="Practice again" onConfirm={startOver} />
      ) : (
        list.value !== null && <a href={routeHash({ screen: "cases" })}>Guided practice</a>
      )}
    </div>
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
