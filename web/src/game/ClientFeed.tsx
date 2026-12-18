import { useState } from "react";
import type { AccountId } from "../api/generated/AccountId";
import type { ClientView } from "../api/generated/ClientView";
import type { GameView } from "../api/generated/GameView";
import {
  accountName,
  capitalise,
  formatAmount,
  formatPayment,
  formatTime,
  fxTag,
  ownAccountNote,
  usdEquivalent,
} from "../format";
import { clientTransactions } from "./clients";
import {
  type Direction,
  type FeedDay,
  type FeedFilter,
  type FeedRow,
  filterFeed,
  filterOptions,
  groupFeed,
  NO_FILTER,
  visibleRows,
} from "./feed";
import { TxnAlerts } from "./ClientAlerts";
import { AlertTag, AmountText, TxnTable } from "./TxnTable";

export type FeedMode = "grouped" | "raw";

const WAY: Record<Direction, string> = { in: "← in", out: "out →", own: "⇄ own" };

/** The client's transactions in the view, filtered, either grouped by counterparty within each
 * day or as the raw feed with every column. */
export function ClientFeed({
  view,
  client,
  mode,
  onMode,
}: {
  view: GameView;
  client: ClientView;
  mode: FeedMode;
  onMode: (mode: FeedMode) => void;
}) {
  const [filter, setFilter] = useState<FeedFilter>(NO_FILTER);
  const all = clientTransactions(view, client);
  const txns = filterFeed(client, all, filter);
  const filtered = Object.values(filter).some((v) => v !== null);
  return (
    <section className="feed" aria-label="Transaction feed">
      <div className="feed-bar">
        <Filters options={filterOptions(view, client, all)} filter={filter} onChange={setFilter} />
        <div role="group" aria-label="Feed" className="feed-switch">
          <button aria-pressed={mode === "grouped"} onClick={() => onMode("grouped")}>
            Grouped
          </button>
          <button aria-pressed={mode === "raw"} onClick={() => onMode("raw")}>
            Raw feed
          </button>
        </div>
      </div>
      {mode === "raw" ? (
        <TxnTable view={view} transactions={txns} />
      ) : (
        <GroupedTable view={view} days={groupFeed(view, client, txns, filtered)} />
      )}
    </section>
  );
}

/** One menu per filter, each offering only what the client's transactions have. */
function Filters({
  options,
  filter,
  onChange,
}: {
  options: ReturnType<typeof filterOptions>;
  filter: FeedFilter;
  onChange: (filter: FeedFilter) => void;
}) {
  const menu = (key: keyof FeedFilter, label: string, choices: [string, string][]) => (
    <label>
      {label}
      <select
        value={filter[key] ?? ""}
        onChange={(e) => onChange({ ...filter, [key]: e.target.value || null })}
      >
        <option value="">All</option>
        {choices.map(([value, text]) => (
          <option key={value} value={value}>
            {text}
          </option>
        ))}
      </select>
    </label>
  );
  return (
    <div className="feed-filters">
      {menu("direction", "Direction", [
        ["in", "In"],
        ["out", "Out"],
        ["own", "Own accounts"],
      ])}
      {menu(
        "format",
        "Format",
        options.formats.map((f) => [f, formatPayment(f)]),
      )}
      {menu(
        "currency",
        "Currency",
        options.currencies.map((c) => [c, c]),
      )}
      {menu(
        "counterparty",
        "Counterparty",
        options.counterparties.map((c) => [c.id, c.name]),
      )}
      {menu("alerted", "Alerts", [["alerted", "Alerted only"]])}
    </div>
  );
}

/** A header per day, latest first, then a row per counterparty and direction, folding past
 * ten rows into "+N more". A filter that matches nothing leaves no day, so one line says so. */
function GroupedTable({ view, days }: { view: GameView; days: FeedDay[] }) {
  const [expanded, setExpanded] = useState<ReadonlySet<number>>(new Set());
  return (
    <div className="table-scroll">
      <table className="grouped">
        <caption>Transactions</caption>
        <thead>
          <tr>
            <th>Way</th>
            <th>Counterparty</th>
            <th>Count</th>
            <th>Total</th>
            <th>Format</th>
            <th>Time</th>
          </tr>
        </thead>
        {days.map((d) => {
          const { shown, more } = visibleRows(d.rows, expanded.has(d.day));
          return (
            <tbody key={d.day}>
              <tr className="day-head">
                <th colSpan={6} scope="colgroup">
                  Day {d.day} · {capitalise(d.weekday)}
                  <span>
                    {d.rows.length === 0
                      ? "no transactions"
                      : `in ${formatAmount(d.inUsd, "USD")} · out ${formatAmount(d.outUsd, "USD")}`}
                  </span>
                </th>
              </tr>
              {shown.map((row) => (
                <GroupRow key={row.key} view={view} row={row} />
              ))}
              {more > 0 && (
                <tr className="more">
                  <td colSpan={6}>
                    <button
                      className="link"
                      onClick={() => setExpanded(new Set([...expanded, d.day]))}
                    >
                      +{more} more
                    </button>
                  </td>
                </tr>
              )}
            </tbody>
          );
        })}
        {days.length === 0 && (
          <tbody>
            <tr className="more">
              <td colSpan={6}>No matching transactions</td>
            </tr>
          </tbody>
        )}
      </table>
    </div>
  );
}

/** A row, red when any of its payments is in an alert; a tap on an alerted row shows its
 * alerts underneath. */
function GroupRow({ view, row }: { view: GameView; row: FeedRow }) {
  const [open, setOpen] = useState(false);
  const alerts = view.alerts.filter((a) => row.txns.some((t) => t.alerts.includes(a.id)));
  const alerted = alerts.length > 0;
  const note = row.direction === "own" ? ownAccountNote(view, row.txns[0]!) : null;
  const time =
    row.first === row.last
      ? formatTime(row.first)
      : `${formatTime(row.first)}–${formatTime(row.last)}`;
  const toggle = () => alerted && setOpen(!open);
  return (
    <>
      <tr className={`group ${row.direction}${alerted ? " alerted" : ""}`} onClick={toggle}>
        <td className="way">{WAY[row.direction]}</td>
        <td className="who">
          {accountName(view, row.counterparty)}
          {row.firstSeen && <span className="new">New</span>}
          {alerted && <AlertTag open={open} onToggle={toggle} />}
          <span className="sub">{note ?? `@ ${bankOf(view, row.counterparty)}`}</span>
        </td>
        <td className="count">{row.txns.length}</td>
        <td className="amount">
          <AmountText
            text={formatAmount(row.total.value, row.total.currency)}
            tag={fxTag(view.case.home_currency, row.currencies)}
            equivalent={usdEquivalent(row.usd, row.total.currency)}
          />
        </td>
        <td className="format">{row.formats.map(formatPayment).join(" / ")}</td>
        <td className="time">{time}</td>
      </tr>
      {open && (
        <tr className="alert-detail">
          <td colSpan={6}>
            <TxnAlerts alerts={alerts} />
          </td>
        </tr>
      )}
    </>
  );
}

/** The bank of a counterparty, or of another client's account. */
function bankOf(view: GameView, id: AccountId): string {
  const other = view.counterparties.find((c) => c.account === id);
  if (other) return other.bank_name;
  return view.clients.flatMap((c) => c.accounts).find((a) => a.id === id)?.bank_name ?? "";
}
