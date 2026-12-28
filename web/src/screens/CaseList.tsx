import { useEffect, useState } from "react";
import { api } from "../api";
import type { CaseListItem } from "../api/generated/CaseListItem";
import type { GameId } from "../api/generated/GameId";
import type { Go } from "../route";
import { Term } from "../Term";
import { type AccountState, google, signIn } from "../Account";
import { useOverlay } from "../overlay";
import { soonest } from "./checkAgain";
import { useCheckAgain } from "./useCheckAgain";
import { errorMessage, useLoaded } from "./useLoaded";

/** `notice` says why the app came back here, if it was sent (a game that's gone, say). A guest gets
 * practice and the way to sign in, instead of a list. */
export function CaseList({
  onOpen,
  notice,
  account,
}: {
  onOpen: Go;
  notice: string | null;
  account: AccountState;
}) {
  const list = useLoaded(() => api.listCases());
  const waits = list.value?.cases.map((c) => c.score?.check_again_ms ?? null) ?? [];
  useCheckAgain(soonest(waits), () => api.listCases(), list.set);
  const reload = () => api.listCases().then(list.set);
  // The player was sent back here, perhaps because their session ended.
  useEffect(() => {
    if (notice !== null) account.reload();
  }, []);
  const { open } = useOverlay();
  const app = google;
  const guest = account.known && account.alias === null;
  const loading = list.error === null && (list.value === null || account.loading);
  if (loading)
    return (
      <main>
        <p>Loading…</p>
      </main>
    );
  return (
    <main>
      <h1>{guest ? "Guided practice" : "Your cases"}</h1>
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
      {guest && app !== null && (
        <section aria-labelledby="real-cases">
          <h2 id="real-cases">Real cases</h2>
          <p>Nobody walks you through these. Sign in to play them, and your practice comes with you.</p>
          <button onClick={() => signIn(app)}>Sign in to play</button>
        </section>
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

/** Deletes the game, after a confirm, and starts the case again. */
function StartOver({ onConfirm }: { onConfirm: () => Promise<void> }) {
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function confirm() {
    setBusy(true);
    setError(null);
    try {
      await onConfirm();
    } catch (e) {
      setError(errorMessage(e));
      setBusy(false);
    }
  }

  if (!confirming)
    return (
      <button className="secondary" onClick={() => setConfirming(true)}>
        Start over
      </button>
    );
  return (
    <span className="inline-row">
      <span>Start over? This game will be deleted.</span>
      <button className="danger" onClick={confirm} disabled={busy}>
        Delete and start over
      </button>
      <button className="secondary" onClick={() => setConfirming(false)} disabled={busy}>
        Cancel
      </button>
      {error !== null && <span role="alert">Couldn't start over: {error}</span>}
    </span>
  );
}
