import { useState } from "react";
import { api } from "../api";
import type { CaseListItem } from "../api/generated/CaseListItem";
import type { GameId } from "../api/generated/GameId";
import type { Go } from "../route";
import { Term } from "../Term";
import { useOverlay } from "../overlay";
import { soonest } from "./checkAgain";
import { useCheckAgain } from "./useCheckAgain";
import { errorMessage, useLoaded } from "./useLoaded";

/** `notice` says why the app came back here, if it was sent (a game that's gone, say). */
export function CaseList({ onOpen, notice }: { onOpen: Go; notice: string | null }) {
  const list = useLoaded(() => api.listCases());
  const waits = list.value?.cases.map((c) => c.score?.check_again_ms ?? null) ?? [];
  useCheckAgain(soonest(waits), () => api.listCases(), list.set);
  // After a discard, the list is read again: the case is back to not started.
  const reload = () => api.listCases().then(list.set);
  const onDiscarded = list.value?.dev_mode === true ? reload : null;
  const { open } = useOverlay();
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
      {list.value === null && list.error === null && <p>Loading…</p>}
      {list.value !== null && (
        <ul>
          {list.value.cases.map((c) => (
            <CaseLine key={c.scenario_id} item={c} onOpen={onOpen} onDiscarded={onDiscarded} />
          ))}
        </ul>
      )}
    </main>
  );
}

/** `onDiscarded` is set only in dev mode, where the dev reset exists. */
function CaseLine({
  item,
  onOpen,
  onDiscarded,
}: {
  item: CaseListItem;
  onOpen: Go;
  onDiscarded: (() => Promise<void>) | null;
}) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const { open: openOverlay } = useOverlay();

  async function start() {
    setBusy(true);
    setError(null);
    try {
      const result = await api.startGame(item.scenario_id);
      // A new game opens with its briefing over its first day; a 409 means one already exists, so it
      // opens as it is.
      onOpen({ screen: "game", gameId: result.gameId });
      if (result.kind === "started") openOverlay("briefing");
    } catch (e) {
      setError(errorMessage(e));
      setBusy(false);
    }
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
      {gameId !== null && onDiscarded !== null && (
        <DiscardGame gameId={gameId} onDiscarded={onDiscarded} />
      )}
      {error !== null && <span role="alert">Couldn't start: {error}</span>}
    </li>
  );
}

/** The dev reset (dev mode only): discard the game, after a confirm, so the case starts again. */
function DiscardGame({
  gameId,
  onDiscarded,
}: {
  gameId: GameId;
  onDiscarded: () => Promise<void>;
}) {
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function discard() {
    setBusy(true);
    setError(null);
    try {
      await api.discardGame(gameId);
      await onDiscarded();
    } catch (e) {
      setError(errorMessage(e));
      setBusy(false);
    }
  }

  if (!confirming)
    return (
      <button className="secondary" onClick={() => setConfirming(true)}>
        Discard game
      </button>
    );
  return (
    <span className="inline-row">
      <span>Discard this game? It can't be undone.</span>
      <button className="danger" onClick={discard} disabled={busy}>
        Confirm discard
      </button>
      <button className="secondary" onClick={() => setConfirming(false)} disabled={busy}>
        Cancel
      </button>
      {error !== null && <span role="alert">Couldn't discard: {error}</span>}
    </span>
  );
}
