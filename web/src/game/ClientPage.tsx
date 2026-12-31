import type { ReactNode } from "react";
import type { ClientView } from "../api/generated/ClientView";
import type { GameView } from "../api/generated/GameView";
import { ClientAlerts } from "./ClientAlerts";
import { ClientCard } from "./ClientCard";
import { ClientFeed } from "./ClientFeed";
import { ClientGraph } from "./ClientGraph";
import { lastDay } from "./clients";
import { CounterpartyList } from "./CounterpartyList";
import { Fold } from "./Fold";
import { windowView } from "./window";

/** Everything about one client, as it stood on day `through`: the card with the `actions` under it,
 * the alerts, who moved money, the graph, and every payment folded. */
export function ClientPage({
  view,
  client,
  through,
  actions,
}: {
  view: GameView;
  client: ClientView;
  through: number;
  actions: ReactNode;
}) {
  const today = view.facts.days.length;
  const shown = windowView(view, through);
  return (
    <>
      <ClientCard client={client} home={view.case.home_currency} actions={actions} />
      <ClientAlerts
        key={`alerts-${client.id}`}
        view={shown}
        client={client}
        day={through}
        today={today}
      />
      <CounterpartyList
        key={`parties-${client.id}-${through}`}
        view={shown}
        client={client}
        day={through}
        today={today}
      />
      <ClientGraph key={`graph-${client.id}`} view={shown} client={client} day={lastDay(shown)} />
      <Fold title="Every payment">
        {() => <ClientFeed key={client.id} view={shown} client={client} day={through} />}
      </Fold>
    </>
  );
}
