import { useEffect } from "react";
import { api } from "../api";
import { CaseLine } from "../game/CaseLine";
import type { DebriefView } from "../api/generated/DebriefView";
import type { GameId } from "../api/generated/GameId";
import type { GameView } from "../api/generated/GameView";
import type { Outcome } from "../api/generated/Outcome";
import type { Typology } from "../api/generated/Typology";
import { DebriefFlow } from "../game/DebriefFlow";
import { TxnTable } from "../game/TxnTable";
import { SarList } from "../game/SarList";
import { ScoreCard } from "../game/ScoreCard";
import { clientName } from "../game/clients";
import { formatTime } from "../format";
import type { Go } from "../route";
import { GRADING_POLL_MS } from "../game/score";
import { LoadError } from "./LoadError";
import { useLoaded } from "./useLoaded";

const OUTCOMES: Record<Outcome, string> = {
  caught: "Caught",
  closed_launderer: "Closed the launderer",
  out_of_sars: "Out of SARs",
  money_gone: "The money's gone",
  gave_up: "Gave up",
};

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

/** The deterministic debrief (PRD §3.6), rendered as the server sends it. The game's view gives
 * the clients' names. */
export function DebriefScreen({ gameId, onOpen }: { gameId: GameId; onOpen: Go }) {
  const loaded = useLoaded(() => Promise.all([api.getGame(gameId), api.getDebrief(gameId)]));
  // Opening the debrief starts the reasons' grading; ask again while it's pending.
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
  const launderer = clientName(game, debrief.launderer);
  return (
    <main>
      <CaseLine header={game.case} />
      <h1>Debrief</h1>
      <h2>{debrief.verdict.text}</h2>
      {debrief.verdict.gloss !== null && <p>{debrief.verdict.gloss}</p>}
      <p>
        {OUTCOMES[debrief.outcome]} · ended on day {debrief.last_day}
      </p>
      <ScoreCard view={game} debrief={debrief} />
      <p>
        The launderer was <strong>{launderer}</strong>. The last payment went out at{" "}
        {formatTime(debrief.cash_out.minute)} on day {debrief.cash_out.day}.
      </p>
      <details className="typology">
        <summary>The pattern: {TYPOLOGIES[debrief.typology]}</summary>
        <p>{debrief.typology_text}</p>
      </details>
      <DebriefFlow view={names} debrief={debrief} />
      <LaundererStory name={launderer} debrief={debrief} />
      <Walkthrough debrief={debrief} />
      <SarList view={game} sars={debrief.sars} />
      <LaundererHistory names={names} name={launderer} debrief={debrief} />
    </main>
  );
}

/** What was normal for the launderer, what changed, and why it was laundering. */
function LaundererStory({ name, debrief }: { name: string; debrief: DebriefView }) {
  const story = debrief.launderer_text;
  return (
    <section aria-labelledby="story">
      <h3 id="story">What {name} was doing</h3>
      <p>Normally: {story.normal}</p>
      <ul aria-label="What changed">
        {story.changed.map((line) => (
          <li key={line}>{line}</li>
        ))}
      </ul>
      <p>{story.why}</p>
      <p>{story.when_visible}</p>
    </section>
  );
}

/** The money timeline: how the laundered money moved, day by day, through the cash-out. */
function Walkthrough({ debrief }: { debrief: DebriefView }) {
  return (
    <section aria-labelledby="walkthrough">
      <h3 id="walkthrough">The money timeline</h3>
      <ol aria-labelledby="walkthrough" className="plain">
        {debrief.walkthrough.map((step) => (
          <li key={step.day}>
            <strong>Day {step.day}:</strong> {step.text}
          </li>
        ))}
      </ol>
    </section>
  );
}

/** The launderer's transactions through the cash-out, as sent, with the laundering ones marked. */
function LaundererHistory({
  names,
  name,
  debrief,
}: {
  names: GameView;
  name: string;
  debrief: DebriefView;
}) {
  return (
    <section aria-labelledby="history">
      <h3 id="history">{name}'s transactions</h3>
      <TxnTable
        view={names}
        transactions={debrief.launderer_transactions}
        laundering={new Set(debrief.laundering_txns)}
      />
    </section>
  );
}
