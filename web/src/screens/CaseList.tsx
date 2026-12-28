import { useState } from "react";
import { api } from "../api";
import type { CaseListItem } from "../api/generated/CaseListItem";
import type { GameId } from "../api/generated/GameId";
import type { Go } from "../route";
import { Term } from "../Term";
import { useOverlay } from "../overlay";
import { soonest } from "./checkAgain";
import { StartOver } from "./StartOver";
import { startCase } from "./startCase";
import { useCheckAgain } from "./useCheckAgain";
import { errorMessage, useLoaded } from "./useLoaded";

/** A signed-in player's cases. `notice` says why the app came back here, if it was sent (a game
 * that's gone, say). */
export function CaseList({ onOpen, notice }: { onOpen: Go; notice: string | null }) {
  const list = useLoaded(() => api.listCases());
  const waits = list.value?.cases.map((c) => c.score?.check_again_ms ?? null) ?? [];
  useCheckAgain(soonest(waits), () => api.listCases(), list.set);
  const reload = () => api.listCases().then(list.set);
  const { open } = useOverlay();
  if (list.error === null && list.value === null)
    return (
      <main>
        <p>Loading…</p>
      </main>
    );
  return (
    <main>
      <h1>Your cases</h1>
      <p>
        One of your five clients is <Term word="laundering money" />. Find them before the money's gone.{" "}
        <button className="link" onClick={() => open("help")}>
          How to play
        </button>
      </p>
      {notice !== null && (
        <p role="alert" className="banner warning">
          {notice}
        </p>
      )}
      {list.error !== null && <p role="alert">Couldn't load your cases: {list.error}</p>}
      {list.value !== null && (
        <ul>
          {list.value.cases.map((c) => (
            <CaseLine key={c.scenario_id} item={c} onOpen={onOpen} onDeleted={reload} />
          ))}
        </ul>
      )}
    </main>
  );
}

/** `onDeleted` reads the list again, once this case's game is gone. */
function CaseLine({
  item,
  onOpen,
  onDeleted,
}: {
  item: CaseListItem;
  onOpen: Go;
  onDeleted: () => Promise<void>;
}) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const { open: openOverlay } = useOverlay();

  async function start() {
    setBusy(true);
    setError(null);
    try {
      await startCase(item.scenario_id, onOpen, openOverlay);
    } catch (e) {
      setError(errorMessage(e));
      setBusy(false);
    }
  }

  async function startOver(gameId: GameId) {
    await api.deleteGame(gameId);
    await onDeleted();
    await start();
  }

  const gameId = item.game_id;
  return (
    <li className="inline-row">
      <span>
        {item.title} · Your bank: {item.bank_name} ({item.country})
      </span>
      {item.score !== undefined && <strong role="status">{item.score.text}</strong>}
      {gameId === null ? (
        <button onClick={start} disabled={busy}>
          Start
        </button>
      ) : item.status === "ended" ? (
        <button onClick={() => onOpen({ screen: "debrief", gameId })}>See debrief</button>
      ) : (
        <button onClick={() => onOpen({ screen: "game", gameId })}>Resume</button>
      )}
      {gameId !== null && item.can_start_over && <StartOver onConfirm={() => startOver(gameId)} />}
      {error !== null && <span role="alert">Couldn't start: {error}</span>}
    </li>
  );
}
