import { useEffect, useRef, useState } from "react";
import { api } from "../api";
import type { CaseListItem } from "../api/generated/CaseListItem";
import { useAccountState } from "../Account";
import { useOverlay } from "../overlay";
import type { Go } from "../route";
import { CaseList } from "./CaseList";
import { startCase } from "./startCase";
import { errorMessage } from "./useLoaded";

/** Where the app opens: a signed-in player's cases, or straight into guided practice for a guest.
 * `notice` says why the app came back here, if it was sent. */
export function Home({ onOpen, notice }: { onOpen: Go; notice: string | null }) {
  const { loading, guest, reload } = useAccountState();
  // The player was sent back here, perhaps because their session ended.
  useEffect(() => {
    if (notice !== null) reload();
  }, []);
  if (loading) return <Loading />;
  return guest ? (
    <OpenPractice onOpen={onOpen} notice={notice} />
  ) : (
    <CaseList onOpen={onOpen} notice={notice} />
  );
}

const Loading = () => (
  <main>
    <p>Loading…</p>
  </main>
);

/** Opens the guest's practice where they left it: a new game, the day they're on, or the debrief. It
 * takes this page's place, so Back doesn't return here, and `notice` goes along. */
function OpenPractice({ onOpen, notice }: { onOpen: Go; notice: string | null }) {
  const [error, setError] = useState<string | null>(null);
  const { open: openOverlay } = useOverlay();

  async function openPractice() {
    setError(null);
    try {
      // A guest's list holds practice only.
      const [practice] = (await api.listCases()).cases;
      if (practice === undefined) throw new Error("there's no practice case right now.");
      await resumeOrStart(practice);
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  async function resumeOrStart({ scenario_id, game_id: gameId, status }: CaseListItem) {
    const options = { replace: true, notice: notice ?? undefined };
    if (gameId === null) await startCase(scenario_id, onOpen, openOverlay, options);
    else onOpen({ screen: status === "ended" ? "debrief" : "game", gameId }, options);
  }

  // Once, even when StrictMode runs the effect twice: the second start would find the first's game.
  const begun = useRef(false);
  useEffect(() => {
    if (begun.current) return;
    begun.current = true;
    openPractice();
  }, []);

  if (error === null) return <Loading />;
  return (
    <main>
      <h1>Guided practice</h1>
      {notice !== null && (
        <p role="alert" className="banner warning">
          {notice}
        </p>
      )}
      <p role="alert">Couldn't open practice: {error}</p>
      <button onClick={openPractice}>Try again</button>
    </main>
  );
}
