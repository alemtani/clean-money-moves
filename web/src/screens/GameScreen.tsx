import { api } from "../api";
import type { ClientId } from "../api/generated/ClientId";
import type { ClientView } from "../api/generated/ClientView";
import type { GameId } from "../api/generated/GameId";
import type { GameView } from "../api/generated/GameView";
import { DayView, EndDayButton } from "../game/DayView";
import { GiveUp } from "../game/GiveUp";
import { useEffect, useState } from "react";
import { DecisionForm } from "../game/DecisionForm";
import { Verdict } from "../game/Verdict";
import { clientAlerts } from "../game/alerts";
import { clientName, openClient, staleNotice } from "../game/clients";
import {
  batch,
  closesEveryone,
  type Choice,
  type Choices,
  EDD,
  missingReasons,
  sarToday,
} from "../game/decisions";
import { Hints } from "../game/Hint";
import { forgetOtherDays, keepChoices, keptChoices } from "../game/kept";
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
  // The day's choices, kept on the device so a refresh brings them back. Once the game moves on (a
  // new day, or another tab's action), the old day's are cleared.
  const [choices, setChoices] = useState<{ version: number; choices: Choices } | null>(null);
  const today =
    choices?.version === view.version
      ? choices.choices
      : keptChoices(localStorage, view.game_id, view.version);
  const choose = (client: ClientId, choice: Choice) => {
    const next = { ...today, [client]: choice };
    keepChoices(localStorage, view.game_id, view.version, next);
    setChoices({ version: view.version, choices: next });
  };
  useEffect(() => forgetOtherDays(localStorage, view.game_id, view.version), [view.game_id, view.version]);
  const { status } = view;
  // The view is already the other tab's; the notice says this tab's action didn't count.
  const stale = action.problem?.kind === "stale" && (
    <p role="alert" className="banner warning">
      {staleNotice(action.problem.action)}
    </p>
  );
  if (status.state === "ended")
    return <Verdict view={view} verdict={status.verdict} notice={stale} />;
  const missing = missingReasons(view, today);
  const sar = sarToday(view, today);
  const everyone = closesEveryone(view, today);
  const actions = (
    <>
      <div className="inline-row">
        <EndDayButton
          onEndDay={() => action.run({ type: "end_day", decisions: batch(view, today) })}
          disabled={action.pending || missing.length > 0 || everyone}
        />
        <GiveUp onGiveUp={() => action.run({ type: "give_up" })} pending={action.pending} />
      </div>
      <DaySummary view={view} choices={today} />
      {missing.length > 0 && (
        <p className="hint">
          Add a reason for {missing.map((id) => clientName(view, id)).join(" and ")} to end the
          day.
        </p>
      )}
      {everyone && (
        <p className="hint">
          You can't close every client: that ends the game with no catch. Keep one open, or
          report one.
        </p>
      )}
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
  const decision = (client: ClientView) => (
    <DecisionForm
      key={client.id}
      client={client}
      choice={today[client.id] ?? EDD}
      onChoice={(choice) => choose(client.id, choice)}
      sarElsewhere={sar !== null && sar !== client.id ? clientName(view, sar) : null}
    />
  );
  const marks = Object.fromEntries(
    batch(view, today).map((d) => [d.client, d.decision === "sar" ? "Report" : "Close"]),
  );
  // The open tab is in the URL, replaced rather than added, so Back doesn't step through tabs.
  const showClient = (client: ClientId) =>
    onOpen({ screen: "game", gameId: view.game_id, client }, { replace: true });
  const shown = openClient(view, openId);
  const moment = {
    // Only a choice the player made: Keep watching is where every client starts.
    choice: (shown && today[shown.id]?.kind) ?? null,
    dayEnded: view.version > 0,
    alerted: shown !== undefined && clientAlerts(view, shown.id).length > 0,
  };
  return (
    <Hints moment={moment}>
      <DayView
        view={view}
        actions={actions}
        decision={decision}
        marks={marks}
        open={openId}
        onOpen={showClient}
      />
    </Hints>
  );
}

/** What End day will send: each close and SAR chosen so far, or that every client stays watched. */
function DaySummary({ view, choices }: { view: GameView; choices: Choices }) {
  const decided = batch(view, choices);
  return (
    <p className="day-summary">
      {decided.length === 0
        ? "You'll keep watching everyone tonight."
        : `Tonight: ${decided
            .map((d) => `${d.decision === "sar" ? "report" : "close"} ${clientName(view, d.client)}`)
            .join(", ")}.`}
    </p>
  );
}
