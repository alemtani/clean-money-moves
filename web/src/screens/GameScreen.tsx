import { api } from "../api";
import type { ClientId } from "../api/generated/ClientId";
import type { ClientView } from "../api/generated/ClientView";
import type { GameId } from "../api/generated/GameId";
import type { GameView } from "../api/generated/GameView";
import { DayView, EndDayButton } from "../game/DayView";
import { GiveUp } from "../game/GiveUp";
import { SarForm } from "../game/SarForm";
import { Verdict } from "../game/Verdict";
import { staleNotice } from "../game/clients";
import { useAction } from "../game/useAction";
import type { Go } from "../route";
import { LoadError } from "./LoadError";
import { useLoaded } from "./useLoaded";

/** Loads the game from the server (this is also the resume), then shows its latest view, with
 * `client`'s tab open. */
export function GameScreen({
  gameId,
  client,
  onOpen,
}: {
  gameId: GameId;
  client: ClientId | undefined;
  onOpen: Go;
}) {
  const game = useLoaded(() => api.getGame(gameId));
  if (game.error !== null) return <LoadError cause={game.cause} gameId={gameId} onOpen={onOpen} />;
  if (game.value === null) return <main>Loading…</main>;
  return <Playing view={game.value} onView={game.set} client={client} onOpen={onOpen} />;
}

function Playing({
  view,
  onView,
  client: openId,
  onOpen,
}: {
  view: GameView;
  onView: (view: GameView) => void;
  client: ClientId | undefined;
  onOpen: Go;
}) {
  const action = useAction(view, onView, (r) =>
    onOpen(r.route, { replace: true, notice: r.notice }),
  );
  const { status } = view;
  // The view is already the other tab's; the notice says this tab's action didn't count.
  const stale = action.problem?.kind === "stale" && (
    <p role="alert" className="banner warning">
      {staleNotice(view, action.problem.action)}
    </p>
  );
  if (status.state === "ended")
    return <Verdict view={view} verdict={status.verdict} notice={stale} />;
  const actions = (
    <>
      <div className="inline-row">
        <EndDayButton onEndDay={() => action.run({ type: "end_day" })} disabled={action.pending} />
        <GiveUp onGiveUp={() => action.run({ type: "give_up" })} pending={action.pending} />
      </div>
      {stale}
      {action.problem?.kind === "refused" && <p role="alert">{action.problem.reason}</p>}
      {action.problem?.kind === "failed" && (
        <p role="alert">Something went wrong: {action.problem.message}</p>
      )}
      {action.problem?.kind === "network" && (
        <p role="alert">
          No connection.{" "}
          <button onClick={action.retry} disabled={action.pending}>
            Try again
          </button>
        </p>
      )}
    </>
  );
  // Only the clients the view names as SAR candidates get the form: none cleared.
  const sarAction = (client: ClientView) =>
    status.sar_candidates.includes(client.id) && (
      <SarForm
        key={client.id}
        client={client}
        pending={action.pending}
        onFile={(reason) => action.run({ type: "file_sar", client: client.id, reason })}
      />
    );
  // The open tab is in the URL, replaced rather than added, so Back doesn't step through tabs.
  const openClient = (client: ClientId) =>
    onOpen({ screen: "game", gameId: view.game_id, client }, { replace: true });
  return (
    <DayView
      view={view}
      actions={actions}
      sarAction={sarAction}
      open={openId}
      onOpen={openClient}
    />
  );
}
