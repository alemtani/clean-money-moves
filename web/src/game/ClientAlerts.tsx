import { type ReactNode, useState } from "react";
import type { AlertView } from "../api/generated/AlertView";
import type { ClientView } from "../api/generated/ClientView";
import type { Currency } from "../api/generated/Currency";
import type { GameView } from "../api/generated/GameView";
import {
  alertMeta,
  clientAlerts,
  latestUpdate,
  marker,
  rationaleText,
  ruleMeaning,
  ruleName,
  shortText,
  splitByDay,
} from "./alerts";
import { PartyRow, totalText } from "./CounterpartyList";
import { isLit, type Lit, useLit } from "./lit";
import { alertParties, type CounterpartyRow, type Total, totals } from "./counterpartyList";

/** Rows shown in each group of an alert before the rest fold into "N more". */
const ROWS = 5;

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
        <AlertItem key={a.id} view={view} client={client} alert={a} day={day} today={today} />
      ))}
    </ul>
  );
  return (
    <section className="alerts" aria-labelledby="alerts-title">
      <h4 id="alerts-title">
        Alerts {day === today ? "today" : `on day ${day}`} · {split.today.length || "none"}
      </h4>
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
 * was last updated. A tap opens what the rule looks for, the exact
 * numbers against it, and who it counted. */
function AlertItem({
  view,
  client,
  alert,
  day,
  today,
}: {
  view: GameView;
  client: ClientView;
  alert: AlertView;
  day: number;
  today: number;
}) {
  const mark = marker(alert, day);
  const name = ruleName(alert.rule);
  const last = latestUpdate(alert);
  const lit = useLit()(`alert:${alert.rule}`);
  return (
    <li className="alert" {...lit} aria-label={`${name} alert`}>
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
        <AlertParties view={view} client={client} alert={alert} day={day} today={today} />
      </details>
    </li>
  );
}

/** Who the alert counted, a row each: first those new on its last day, then those new since the
 * days it measured began, then those seen before, each with the most money first. A single group has
 * nothing to be told apart from, so no heading. On `day`, what's from that day is tagged new: a
 * name, or else its payments, unless the alert measures that day alone. */
function AlertParties({
  view,
  client,
  alert,
  day,
  today,
}: {
  view: GameView;
  client: ClientView;
  alert: AlertView;
  day: number;
  today: number;
}) {
  const parties = alertParties(view, client, alert);
  const groups = Object.values(parties).filter((rows) => rows.length > 0).length;
  const { day: last, rationale } = latestUpdate(alert);
  const when = last === today ? "today" : `on day ${last}`;
  const isLatest = last === day;
  const newDay = isLatest && rationale.window_from < last ? last : null;
  const lit = useLit();
  // The same counterparty may be in another alert's list, which stays dimmed.
  const rowLit = (r: CounterpartyRow): Lit =>
    isLit(lit(`alert:${alert.rule}`)) ? lit(`counted:${r.name}`) : {};
  const singled = new Map(alert.updates.flatMap((u) => u.singled_out).map((id) => [id, alert]));
  const group = (rows: CounterpartyRow[], title: string) =>
    rows.length > 0 && (
      <PartyGroup
        title={groups > 1 ? `${rows.length} ${title}` : null}
        totals={totals(
          client,
          rows.flatMap((r) => r.payments),
        )}
        rows={rows}
        home={view.case.home_currency}
        unfolded={rows.slice(ROWS).some((r) => isLit(rowLit(r)))}
        row={(r) => (
          <PartyRow
            key={r.key}
            client={client}
            row={{ ...r, isNew: r.isNew && isLatest }}
            newDay={newDay}
            home={view.case.home_currency}
            lastPaid={`day ${r.payments[0]!.day}`}
            when={when}
            singled={singled}
            lit={rowLit(r)}
          />
        )}
      />
    );
  return (
    <>
      {group(parties.today, `first seen ${when}`)}
      {group(parties.earlier, "first seen in the days before")}
      {group(parties.known, "seen before that")}
    </>
  );
}

function PartyGroup({
  title,
  totals,
  rows,
  home,
  unfolded,
  row,
}: {
  title: string | null;
  totals: Total[];
  rows: CounterpartyRow[];
  home: Currency;
  unfolded: boolean;
  row: (r: CounterpartyRow) => ReactNode;
}) {
  const [all, setAll] = useState(false);
  const shown = all || unfolded ? rows : rows.slice(0, ROWS);
  const more = rows.length - shown.length;
  return (
    <div className="alert-parties">
      {title !== null && (
        <h5>
          {title} · {totalText(totals, home)}
        </h5>
      )}
      <ul className="party-list">{shown.map(row)}</ul>
      {more > 0 && (
        <button className="unfold" onClick={() => setAll(true)}>
          {more} more
        </button>
      )}
    </div>
  );
}

/** The alerts that single out one transaction, each with its rule and what it measured. */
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
