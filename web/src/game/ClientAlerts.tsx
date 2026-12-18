import type { AlertView } from "../api/generated/AlertView";
import type { ClientView } from "../api/generated/ClientView";
import type { GameView } from "../api/generated/GameView";
import type { TxnView } from "../api/generated/TxnView";
import { accountName, formatAmount, formatTime } from "../format";
import {
  alertMeta,
  alertTxnIds,
  clientAlerts,
  latestUpdate,
  marker,
  rationaleText,
  ruleName,
} from "./alerts";
import { directionOf } from "./feed";

/** The client's alerts through `day`, most recently updated first, each with its rule, its
 * marker on `day`, its rationale, and its transactions a tap away. */
export function ClientAlerts({
  view,
  client,
  day,
}: {
  view: GameView;
  client: ClientView;
  day: number;
}) {
  const alerts = clientAlerts(view, client.id);
  return (
    <section className="alerts" aria-labelledby="alerts-title">
      <h4 id="alerts-title">
        Alerts · {alerts.length === 0 ? "none" : alerts.length} through day {day}
      </h4>
      {alerts.length > 0 && (
        <ul className="alert-list">
          {alerts.map((a) => (
            <AlertItem key={a.id} view={view} client={client} alert={a} day={day} />
          ))}
        </ul>
      )}
    </section>
  );
}

function AlertItem({
  view,
  client,
  alert,
  day,
}: {
  view: GameView;
  client: ClientView;
  alert: AlertView;
  day: number;
}) {
  const mark = marker(alert, day);
  const name = ruleName(alert.rule);
  const txns = alertTxnIds(alert).flatMap((id) => view.transactions.filter((t) => t.id === id));
  return (
    <li className="alert" aria-label={`${name} alert`}>
      <p className="alert-head">
        <strong>{name}</strong>
        {mark && <span className={`alert-mark ${mark}`}>{mark === "new" ? "New" : "Updated"}</span>}
      </p>
      <p>{rationaleText(latestUpdate(alert).rationale)}</p>
      <p className="sub">{alertMeta(alert)}</p>
      <details className="alert-txns">
        <summary>Its transactions</summary>
        <ul>
          {txns.map((t) => (
            <li key={t.id}>{txnLine(view, client, t)}</li>
          ))}
        </ul>
      </details>
    </li>
  );
}

/** "d3 15:00 · out → Outback Tours Test Pty · A$12,000.00", on the client's side. */
function txnLine(view: GameView, client: ClientView, t: TxnView): string {
  const into = directionOf(client, t) === "in";
  const amount = into
    ? formatAmount(t.amount_received, t.currency_received)
    : formatAmount(t.amount_paid, t.currency_paid);
  const way = into ? `in ← ${accountName(view, t.from)}` : `out → ${accountName(view, t.to)}`;
  return `d${t.day} ${formatTime(t.minute)} · ${way} · ${amount}`;
}

/** The alerts holding one transaction, each with its rule and where it stands. */
export function TxnAlerts({ alerts }: { alerts: AlertView[] }) {
  return (
    <ul className="txn-alerts" aria-label="Alerts on this transaction">
      {alerts.map((a) => (
        <li key={a.id}>
          <strong>{ruleName(a.rule)}</strong> · {rationaleText(latestUpdate(a).rationale)}
        </li>
      ))}
    </ul>
  );
}
