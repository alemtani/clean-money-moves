import { Fragment, useState } from "react";
import type { Currency } from "../api/generated/Currency";
import type { GameView } from "../api/generated/GameView";
import type { TxnId } from "../api/generated/TxnId";
import type { TxnView } from "../api/generated/TxnView";
import {
  accountName,
  formatAmount,
  formatPayment,
  formatTime,
  fxTag,
  ownAccountNote,
  homeEquivalent,
} from "../format";
import { Term } from "../Term";
import { tableWords } from "../terms";
import type { SingledOut } from "./alerts";
import { TxnAlerts } from "./ClientAlerts";
import { type FeedSort, LATEST_FIRST, type SortKey, sortTxns } from "./feed";

const COLUMNS: [SortKey, string][] = [
  ["day", "Day"],
  ["time", "Time"],
  ["from", "From"],
  ["to", "To"],
  ["paid", "Paid"],
  ["received", "Received"],
  ["format", "Format"],
  ["reference", "Reference"],
];
// A new column sorts largest or latest first for days and amounts, A to Z otherwise.
const DESCENDING_FIRST = new Set<SortKey>(["day", "paid", "received"]);

/** The given transactions, the latest day first, in time order within a day, or sorted by the
 * column whose heading was tapped; a second tap reverses it. Rows in `laundering` (the
 * debrief's) are marked. A row in `singled` is red, and a tap on it shows the alerts that single it
 * out. */
export function TxnTable({
  view,
  transactions,
  laundering,
  singled,
}: {
  view: GameView;
  transactions: TxnView[];
  laundering?: ReadonlySet<TxnId>;
  singled?: SingledOut;
}) {
  const [sort, setSort] = useState<FeedSort>(LATEST_FIRST);
  const [open, setOpen] = useState<ReadonlySet<TxnId>>(new Set());
  const toggle = (id: TxnId) => {
    const next = new Set(open);
    if (!next.delete(id)) next.add(id);
    setOpen(next);
  };
  const sorted = sortTxns(view, transactions, sort);
  const pick = (key: SortKey) =>
    setSort(
      key === sort.key
        ? { key, descending: !sort.descending }
        : { key, descending: DESCENDING_FIRST.has(key) },
    );
  const words = tableWords(transactions, view.case.home_currency);
  return (
    <div className="table-scroll raw-scroll">
      {words.length > 0 && (
        <p className="table-words">
          {words.map((word) => (
            <Term key={word} word={word} />
          ))}
        </p>
      )}
      <table className="raw">
        <caption>Transactions</caption>
        <thead>
          <tr>
            {COLUMNS.map(([key, name]) => (
              <th
                key={key}
                aria-sort={
                  key === sort.key ? (sort.descending ? "descending" : "ascending") : undefined
                }
              >
                <button className="sort" onClick={() => pick(key)}>
                  {name}
                  {key === sort.key && <span aria-hidden="true">{arrow(sort)}</span>}
                </button>
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {sorted.map((t) => (
            <Fragment key={t.id}>
              <tr
                className={rowClass(t, laundering, singled)}
                onClick={singled?.has(t.id) ? () => toggle(t.id) : undefined}
              >
                <td className="day">{t.day}</td>
                <td className="time">{formatTime(t.minute)}</td>
                <td className="from">{accountName(view, t.from)}</td>
                <Recipient view={view} txn={t} />
                <Amount
                  side="paid"
                  amount={t.amount_paid}
                  currency={t.currency_paid}
                  equivalent={t.home_paid}
                  home={view.case.home_currency}
                />
                <Amount
                  side={
                    t.amount_received === t.amount_paid && t.currency_received === t.currency_paid
                      ? "received same"
                      : "received"
                  }
                  amount={t.amount_received}
                  currency={t.currency_received}
                  equivalent={t.home_received}
                  home={view.case.home_currency}
                />
                <td className="format">{formatPayment(t.format)}</td>
                <td className="reference">
                  {t.reference}
                  {singled?.has(t.id) && (
                    <AlertTag open={open.has(t.id)} onToggle={() => toggle(t.id)} />
                  )}
                  {laundering?.has(t.id) && <span className="sub laundering-tag">Laundering</span>}
                </td>
              </tr>
              {open.has(t.id) && singled?.has(t.id) && (
                <tr className="alert-detail">
                  <td colSpan={COLUMNS.length}>
                    <TxnAlerts alerts={singled.get(t.id)!} home={view.case.home_currency} />
                  </td>
                </tr>
              )}
            </Fragment>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function rowClass(
  t: TxnView,
  laundering: ReadonlySet<TxnId> | undefined,
  singled: SingledOut | undefined,
): string | undefined {
  const classes = [
    ...(laundering?.has(t.id) ? ["laundering"] : []),
    ...(singled?.has(t.id) ? ["alerted"] : []),
  ];
  return classes.length > 0 ? classes.join(" ") : undefined;
}

/** The word "Alert" on a red row, so colour isn't the only mark; it opens the row's
 * alerts. The row's own tap does the same, so the button stops the tap going on to it. */
export function AlertTag({ open, onToggle }: { open: boolean; onToggle: () => void }) {
  return (
    <button
      className="alert-tag"
      aria-expanded={open}
      onClick={(e) => {
        e.stopPropagation();
        onToggle();
      }}
    >
      Alert
    </button>
  );
}

function arrow(sort: FeedSort): string {
  return sort.descending ? " ▼" : " ▲";
}

/** Who received it, noted when the money stayed with the client. */
function Recipient({ view, txn }: { view: GameView; txn: TxnView }) {
  const note = ownAccountNote(view, txn);
  return (
    <td className="to">
      {accountName(view, txn.to)}
      {note !== null && <span className="sub">{note}</span>}
    </td>
  );
}

/** An amount in its own currency, tagged FX when foreign, with its home-currency equivalent under a foreign one. */
function Amount({
  side,
  amount,
  currency,
  equivalent,
  home,
}: {
  side: "paid" | "received" | "received same";
  amount: number;
  currency: Currency;
  equivalent: number;
  home: Currency;
}) {
  return (
    <td className={`amount ${side}`}>
      <AmountText
        text={formatAmount(amount, currency)}
        tag={fxTag(home, [currency])}
        equivalent={homeEquivalent(equivalent, currency, home)}
      />
    </td>
  );
}

/** An amount, its FX tag if any, and its home-currency equivalent, if any, under it. */
export function AmountText({
  text,
  tag,
  equivalent,
}: {
  text: string;
  tag: string | null;
  equivalent: string | null;
}) {
  return (
    <>
      {text}
      {tag !== null && <span className="fx">{tag}</span>}
      {equivalent !== null && <span className="sub">{equivalent}</span>}
    </>
  );
}
