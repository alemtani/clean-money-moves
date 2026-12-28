import { useEffect } from "react";
import type { GameId } from "../api/generated/GameId";
import { useAccountState } from "../Account";
import type { Go } from "../route";
import { redirectFor } from "./redirect";
import { errorMessage } from "./useLoaded";

/** A game that couldn't be loaded, with the way back. A game that's gone, or a debrief that
 * isn't open yet, goes where `redirectFor` says instead. */
export function LoadError({
  cause,
  gameId,
  onOpen,
}: {
  cause: unknown;
  gameId: GameId;
  onOpen: Go;
}) {
  const { guest } = useAccountState();
  const redirect = redirectFor(cause, gameId);
  useEffect(() => {
    if (redirect !== null) onOpen(redirect.route, { replace: true, notice: redirect.notice });
  }, []);
  if (redirect !== null) return null;
  return (
    <main>
      <p role="alert">Couldn't load this game: {errorMessage(cause)}</p>
      <a href="#/">{guest ? "Guided practice" : "Your cases"}</a>
    </main>
  );
}
