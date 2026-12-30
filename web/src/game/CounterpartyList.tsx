import { useState } from "react";
import type { ClientView } from "../api/generated/ClientView";
import type { Currency } from "../api/generated/Currency";
import type { GameView } from "../api/generated/GameView";
import type { TxnId } from "../api/generated/TxnId";
import type { TxnView } from "../api/generated/TxnView";
import { formatAmount, formatPayment, formatShort, formatTime } from "../format";
import { MaybeTerm } from "../Term";
import { ruleNames, singledOut } from "./alerts";
import { clientDaily } from "./clients";
import { clientSide, counterpartyList, type CounterpartyRow, type Total } from "./counterpartyList";
import { type Direction, directionOf } from "./feed";
import { isLit, type Lit, useLit } from "./lit";

/** Rows shown before the rest of the day's fold into "N more today". */
const ROWS = 8;
const ARROW: Record<Direction, string> = { in: "←", out: "→", own: "⇄" };
const WAY: Record<Direction, string> = { in: " in", out: " out", own: "" };

/** Who the client dealt with on `day`, one row each, opening into every payment since day 1; the
 * counterparties quiet that day are folded underneath. Red marks what that day's
 * alerts single out. `today` is the game's day. */
export function CounterpartyList({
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
  const [all, setAll] = useState(false);
  const home = view.case.home_currency;
  const list = counterpartyList(view, client, day);
  const lit = useLit();
  const partyLit = (row: CounterpartyRow) => lit(`counterparty:${row.name}`);
  // A lit row past the fold opens it.
  const unfolded = all || list.today.slice(ROWS).some((row) => isLit(partyLit(row)));
  const shown = unfolded ? list.today : list.today.slice(0, ROWS);
  const more = list.today.length - shown.length;
  const totals = clientDaily(view, client.id).find((d) => d.day === day);
  const singled = singledOut(view, client.id, day);
  const when = day === today ? "today" : "that day";
  const lastPaid = (row: CounterpartyRow) => {
    const latest = row.payments[0]!;
    return latest.day === day ? formatTime(latest.minute) : `day ${latest.day}`;
  };
  const rows = (items: CounterpartyRow[]) => (
    <ul className="party-list">
      {items.map((row) => (
        <PartyRow
          key={row.key}
          lit={partyLit(row)}
          client={client}
          row={row}
          home={home}
          when={when}
          lastPaid={lastPaid(row)}
          singled={singled}
          rules={ruleNames(
            singled,
            row.payments.map((t) => t.id),
          )}
        />
      ))}
    </ul>
  );
  return (
    <section className="parties" aria-labelledby="parties-title">
      <h4 id="parties-title">Who moved money {day === today ? "today" : `on day ${day}`}</h4>
      {totals && list.today.length > 0 && (
        <p className="sub" {...lit("totals")}>
          {formatShort(totals.money_in_home, home)} in, {formatShort(totals.money_out_home, home)}{" "}
          out. Each row adds up every payment since day 1.
        </p>
      )}
      {list.today.length === 0 ? <p className="sub">Nobody. No payments.</p> : rows(shown)}
      {more > 0 && (
        <button className="unfold" onClick={() => setAll(true)}>
          {more} more {when}
        </button>
      )}
      {list.quiet.length > 0 && (
        <details className="quiet">
          <summary>
            {list.quiet.length} quiet {when}
          </summary>
          {rows(list.quiet)}
        </details>
      )}
    </section>
  );
}

/** One counterparty: which way the money went, how many payments and how much, and when the last
 * one was (`lastPaid`). `when` names the day shown: "today" or "that day". Red when a payment of theirs is
 * `singled` out; `rules` names the alerts that do, where the list isn't an alert's own. `newDay` tags
 * that day's payments new, where the name isn't. `lit` marks the row guided practice lights. */
export function PartyRow({
  client,
  row,
  home,
  when,
  lastPaid,
  singled,
  rules = [],
  newDay = null,
  lit,
}: {
  client: ClientView;
  row: CounterpartyRow;
  home: Currency;
  when: string;
  lastPaid: string;
  singled: ReadonlyMap<TxnId, unknown>;
  rules?: string[];
  newDay?: number | null;
  lit?: Lit;
}) {
  const count = row.payments.length;
  const alerted = row.payments.some((t) => singled.has(t.id));
  const ways = row.totals.map((t) => t.direction);
  return (
    <li className={alerted ? "party alerted" : "party"} {...lit}>
      <details>
        <summary>
          <span className={`way ${ways.length > 1 ? "both" : ways[0]}`} aria-hidden="true">
            {ways.length > 1 ? "↔" : ARROW[ways[0]!]}
          </span>
          <span className="who">
            {row.name}
            {row.isNew && <span className="new">New</span>}
          </span>
          <span className="amount">{totalText(row.totals, home)}</span>
          <span className="sub">
            {count === 1 ? "1 payment" : `${count} payments`}
            {row.today > 0 && row.today < count && `, ${row.today} ${when}`}
            {rules.length > 0 && <span className="rule"> · {rules.join(", ")}</span>}
          </span>
          <span className="sub when">{lastPaid}</span>
        </summary>
        {row.bank !== null && <p className="sub">Banks with {row.bank}</p>}
        <ul className="payments">
          {row.payments.map((t) => (
            <Payment
              key={t.id}
              client={client}
              txn={t}
              alerted={singled.has(t.id)}
              isNew={!row.isNew && t.day === newDay}
            />
          ))}
        </ul>
      </details>
    </li>
  );
}

/** "£500 in, £1.2k out". */
export function totalText(totals: Total[], home: Currency): string {
  return totals.map((t) => formatShort(t.value, home) + WAY[t.direction]).join(", ");
}

/** One payment, exactly: when, what the payer wrote, how it was paid and how much. Red when
 * `alerted`. */
function Payment({
  client,
  txn,
  alerted,
  isNew,
}: {
  client: ClientView;
  txn: TxnView;
  alerted: boolean;
  isNew: boolean;
}) {
  const direction = directionOf(client, txn);
  const side = clientSide(direction, txn);
  return (
    <li className={alerted ? "alerted" : undefined}>
      <span>
        d{txn.day} {formatTime(txn.minute)}
      </span>
      <span>
        {txn.reference && `${txn.reference} · `}
        <MaybeTerm text={formatPayment(txn.format)} />
        {isNew && <span className="new">New</span>}
      </span>
      <strong>
        {formatAmount(side.value, side.currency)}
        {WAY[direction]}
      </strong>
    </li>
  );
}
