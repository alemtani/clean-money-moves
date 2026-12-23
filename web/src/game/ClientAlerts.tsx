import type { AlertView } from "../api/generated/AlertView";
import type { ClientView } from "../api/generated/ClientView";
import type { Currency } from "../api/generated/Currency";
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
  ruleMeaning,
  ruleName,
  shortText,
  splitByDay,
} from "./alerts";
import { directionOf } from "./feed";
import { Hint } from "./Hint";

/** The client's alerts on `day`, one short line each, most recently updated first; the ones last
 * updated before it are folded underneath. `today` is the game's day, which `day` may be before. */
export function ClientAlerts({
  view,
  client,
  day,
  today,
}: {
  view: GameView;
  client: ClientView;
  day: number;
  today: number;
}) {
  const split = splitByDay(clientAlerts(view, client.id), day);
  const list = (alerts: AlertView[]) => (
    <ul className="alert-list">
      {alerts.map((a) => (
        <AlertItem key={a.id} view={view} client={client} alert={a} day={day} />
      ))}
    </ul>
  );
  return (
    <section className="alerts" aria-labelledby="alerts-title">
      <h4 id="alerts-title">
        Alerts {day === today ? "today" : `on day ${day}`} · {split.today.length || "none"}
      </h4>
      <Hint of={["alert"]} />
      {split.today.length > 0 && list(split.today)}
      {split.earlier.length > 0 && (
        <details className="alerts-earlier">
          <summary>{split.earlier.length} from earlier days</summary>
          {list(split.earlier)}
        </details>
      )}
    </section>
  );
}

/** One alert: what it measured in a short line, its rule and its marker on `day`, or the day it
 * was last updated. A tap opens what the rule looks for, the exact numbers against it, and its transactions. */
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
  const last = latestUpdate(alert);
  const txns = alertTxnIds(alert).flatMap((id) => view.transactions.filter((t) => t.id === id));
  return (
    <li className="alert" aria-label={`${name} alert`}>
      <details>
        <summary>
          <strong>{shortText(last.rationale, view.case.home_currency)}</strong>
          {mark ? (
            <span className={`alert-mark ${mark}`}>{mark === "new" ? "New" : "Updated"}</span>
          ) : (
            <span className="alert-day">Day {last.day}</span>
          )}
          <span className="alert-rule">{name}</span>
        </summary>
        <p>{ruleMeaning(alert.rule)}</p>
        <p>{rationaleText(last.rationale, view.case.home_currency)}</p>
        <p className="sub">{alertMeta(alert)}</p>
        <ul className="alert-txns">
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

/** The alerts holding one transaction, each with its rule and what it measured. */
export function TxnAlerts({ alerts, home }: { alerts: AlertView[]; home: Currency }) {
  return (
    <ul className="txn-alerts" aria-label="Alerts on this transaction">
      {alerts.map((a) => (
        <li key={a.id}>
          <strong>{ruleName(a.rule)}</strong> · {shortText(latestUpdate(a).rationale, home)}
        </li>
      ))}
    </ul>
  );
}
