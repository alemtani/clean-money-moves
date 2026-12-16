import { useState } from "react";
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
  usdEquivalent,
} from "../format";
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
 * debrief's) are marked. */
export function TxnTable({
  view,
  transactions,
  laundering,
}: {
  view: GameView;
  transactions: TxnView[];
  laundering?: ReadonlySet<TxnId>;
}) {
  const [sort, setSort] = useState<FeedSort>(LATEST_FIRST);
  const sorted = sortTxns(view, transactions, sort);
  const pick = (key: SortKey) =>
    setSort(
      key === sort.key
        ? { key, descending: !sort.descending }
        : { key, descending: DESCENDING_FIRST.has(key) },
    );
  return (
    <div className="table-scroll raw-scroll">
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
            <tr key={t.id} className={laundering?.has(t.id) ? "laundering" : undefined}>
              <td className="day">{t.day}</td>
              <td className="time">{formatTime(t.minute)}</td>
              <td className="from">{accountName(view, t.from)}</td>
              <Recipient view={view} txn={t} />
              <Amount
                side="paid"
                amount={t.amount_paid}
                currency={t.currency_paid}
                usd={t.usd_paid}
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
                usd={t.usd_received}
                home={view.case.home_currency}
              />
              <td className="format">{formatPayment(t.format)}</td>
              <td className="reference">
                {t.reference}
                {laundering?.has(t.id) && <span className="sub laundering-tag">Laundering</span>}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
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

/** An amount in its own currency, tagged FX when foreign, with its USD equivalent under it. */
function Amount({
  side,
  amount,
  currency,
  usd,
  home,
}: {
  side: "paid" | "received" | "received same";
  amount: number;
  currency: Currency;
  usd: number;
  home: Currency;
}) {
  return (
    <td className={`amount ${side}`}>
      <AmountText
        text={formatAmount(amount, currency)}
        tag={fxTag(home, [currency])}
        equivalent={usdEquivalent(usd, currency)}
      />
    </td>
  );
}

/** An amount, its FX tag if any, and its USD equivalent, if any, under it. */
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
