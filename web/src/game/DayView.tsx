import { type ReactNode, useState } from "react";
import { CaseLine } from "./CaseLine";
import type { ClientId } from "../api/generated/ClientId";
import type { ClientView } from "../api/generated/ClientView";
import type { GameView } from "../api/generated/GameView";
import { capitalise } from "../format";
import { ClientAlerts } from "./ClientAlerts";
import { ClientCard } from "./ClientCard";
import { ClientTabs } from "./ClientTabs";
import { ResolvedList } from "./ResolvedList";
import { SarBanner } from "./SarBanner";
import { ClientGraph } from "./ClientGraph";
import { clientDaily, lastDay } from "./clients";
import { DayWindowControl } from "./DayWindowControl";
import { MoneyChart } from "./MoneyChart";
import { ClientFeed } from "./ClientFeed";
import { CounterpartyList } from "./CounterpartyList";
import { Fold } from "./Fold";
import { type DayWindow, through, windowView } from "./window";

/** The case header, the day, the actions, the morning banner, the resolved clients, the open
 * clients' tabs. `decision` gives an open client's decision for the day, under its card; `marks`
 * label the tabs with one. `open` is the open tab; none, or one the view doesn't have, is the
 * first. */
export function DayView({
  view,
  actions,
  decision,
  marks,
  open,
  onOpen,
}: {
  view: GameView;
  actions: ReactNode;
  decision: (client: ClientView) => ReactNode;
  marks: Partial<Record<ClientId, string>>;
  open: ClientId | undefined;
  onOpen: (client: ClientId) => void;
}) {
  const { status } = view;
  const client = view.clients.find((c) => c.id === open) ?? view.clients[0];
  // The day window is view state: it moves what the panel shows, not the game.
  const [win, setWin] = useState<DayWindow | null>(null);
  const today = view.facts.days.length;
  const n = through(win, today);
  const shown = windowView(view, n);
  const moveTo = (day: number) => setWin({ through: day, setOn: today });
  return (
    <main>
      <CaseLine
        header={view.case}
        startDay={status.state === "playing" && view.version === 0 ? status.day : null}
      />
      {status.state === "playing" && (
        <div className="inline-row">
          <h2>
            Day {status.day} · {capitalise(status.weekday)}
          </h2>
          <span>{status.sars_left === 1 ? "1 SAR left" : `${status.sars_left} SARs left`}</span>
        </div>
      )}
      {actions}
      <SarBanner view={view} />
      <ResolvedList view={view} />
      {client && (
        <>
          <DayWindowControl days={view.facts.days} through={n} today={today} onChange={moveTo} />
          <ClientTabs clients={view.clients} marks={marks} open={client.id} onOpen={onOpen} />
          <div role="tabpanel" id="client-panel" aria-labelledby={`tab-${client.id}`}>
            <ClientCard
              client={client}
              home={view.case.home_currency}
              actions={decision(client)}
            />
            <ClientAlerts
              key={`alerts-${client.id}`}
              view={shown}
              client={client}
              day={n}
              today={today}
            />
            <CounterpartyList
              key={`parties-${client.id}-${n}`}
              view={shown}
              client={client}
              day={n}
              today={today}
            />
            <Fold title="Graph of who pays whom">
              {() => (
                <ClientGraph key={client.id} view={shown} client={client} day={lastDay(shown)} />
              )}
            </Fold>
            <Fold title="Money in and out by day">
              {() => (
                <MoneyChart days={clientDaily(shown, client.id)} selected={n} onPick={moveTo} />
              )}
            </Fold>
            <Fold title="Every payment">
              {() => <ClientFeed key={client.id} view={shown} client={client} />}
            </Fold>
          </div>
        </>
      )}
    </main>
  );
}

export function EndDayButton({ onEndDay, disabled }: { onEndDay: () => void; disabled: boolean }) {
  return (
    <button onClick={onEndDay} disabled={disabled}>
      End day
    </button>
  );
}
