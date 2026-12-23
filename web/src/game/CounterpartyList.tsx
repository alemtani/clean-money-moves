import { useState } from "react";
import type { ClientView } from "../api/generated/ClientView";
import type { Currency } from "../api/generated/Currency";
import type { GameView } from "../api/generated/GameView";
import type { TxnView } from "../api/generated/TxnView";
import { formatAmount, formatPayment, formatShort, formatTime } from "../format";
import { MaybeTerm } from "../Term";
import { clientDaily } from "./clients";
import { clientSide, counterpartyList, type CounterpartyRow, type Total } from "./counterpartyList";
import { type Direction, directionOf } from "./feed";

/** Rows shown before the rest of the day's fold into "N more today". */
const ROWS = 8;
const ARROW: Record<Direction, string> = { in: "←", out: "→", own: "⇄" };
const WAY: Record<Direction, string> = { in: " in", out: " out", own: "" };

/** Who the client dealt with on `day`, one row each, opening into every payment since day 1; the
 * counterparties quiet that day are folded underneath. `today` is the game's day. */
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
  const shown = all ? list.today : list.today.slice(0, ROWS);
  const more = list.today.length - shown.length;
  const totals = clientDaily(view, client.id).find((d) => d.day === day);
  const when = day === today ? "today" : "that day";
  const rows = (items: CounterpartyRow[]) => (
    <ul className="party-list">
      {items.map((row) => (
        <Row key={row.key} client={client} row={row} home={home} day={day} when={when} />
      ))}
    </ul>
  );
  return (
    <section className="parties" aria-labelledby="parties-title">
      <h4 id="parties-title">Who moved money {day === today ? "today" : `on day ${day}`}</h4>
      {totals && list.today.length > 0 && (
        <p className="sub">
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
 * one was. `when` names the day shown: "today" or "that day". */
function Row({
  client,
  row,
  home,
  day,
  when,
}: {
  client: ClientView;
  row: CounterpartyRow;
  home: Currency;
  day: number;
  when: string;
}) {
  const latest = row.payments[0]!;
  const count = row.payments.length;
  const ways = row.totals.map((t) => t.direction);
  return (
    <li className="party">
      <details>
        <summary>
          <span className={`way ${ways.length > 1 ? "both" : ways[0]}`} aria-hidden="true">
            {ways.length > 1 ? "↔" : ARROW[ways[0]!]}
          </span>
          <span className="who">
            {row.name}
            {row.isNew && <span className="new">New</span>}
          </span>
          <span className="amount">{row.totals.map((t) => short(t, home)).join(", ")}</span>
          <span className="sub">
            {count === 1 ? "1 payment" : `${count} payments`}
            {row.today > 0 && row.today < count && `, ${row.today} ${when}`}
          </span>
          <span className="sub when">
            {latest.day === day ? formatTime(latest.minute) : `day ${latest.day}`}
          </span>
        </summary>
        {row.bank !== null && <p className="sub">Banks with {row.bank}</p>}
        <ul className="payments">
          {row.payments.map((t) => (
            <Payment key={t.id} client={client} txn={t} />
          ))}
        </ul>
      </details>
    </li>
  );
}

function short(total: Total, home: Currency): string {
  return formatShort(total.value, home) + WAY[total.direction];
}

/** One payment, exactly: when, what the payer wrote, how it was paid and how much. */
function Payment({ client, txn }: { client: ClientView; txn: TxnView }) {
  const direction = directionOf(client, txn);
  const side = clientSide(direction, txn);
  return (
    <li>
      <span>
        d{txn.day} {formatTime(txn.minute)}
      </span>
      <span>
        {txn.reference && `${txn.reference} · `}
        <MaybeTerm text={formatPayment(txn.format)} />
      </span>
      <strong>
        {formatAmount(side.value, side.currency)}
        {WAY[direction]}
      </strong>
    </li>
  );
}
