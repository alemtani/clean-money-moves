import type { Currency } from "../api/generated/Currency";
import type { GameView } from "../api/generated/GameView";
import type { TxnId } from "../api/generated/TxnId";
import type { TxnView } from "../api/generated/TxnView";
import {
  accountName,
  formatAmount,
  formatPayment,
  formatTime,
  ownAccountNote,
  usdEquivalent,
} from "../format";

/** The given transactions, the latest day first, in time order within a day. Rows in
 * `laundering` (the debrief's) are marked. */
export function TxnTable({
  view,
  transactions,
  laundering,
}: {
  view: GameView;
  transactions: TxnView[];
  laundering?: ReadonlySet<TxnId>;
}) {
  // The server sends (day, minute, ID) order; a stable sort on day alone keeps it within a day.
  const latestDayFirst = [...transactions].sort((a, b) => b.day - a.day);
  return (
    <div className="table-scroll">
      <table>
        <caption>Transactions</caption>
        <thead>
          <tr>
            <th>Day</th>
            <th>Time</th>
            <th>From</th>
            <th>To</th>
            <th>Paid</th>
            <th>Received</th>
            <th>Format</th>
            <th>Reference</th>
          </tr>
        </thead>
        <tbody>
          {latestDayFirst.map((t) => (
            <tr key={t.id} className={laundering?.has(t.id) ? "laundering" : undefined}>
              <td>{t.day}</td>
              <td>{formatTime(t.minute)}</td>
              <td>{accountName(view, t.from)}</td>
              <Recipient view={view} txn={t} />
              <Amount amount={t.amount_paid} currency={t.currency_paid} usd={t.usd_paid} />
              <Amount
                amount={t.amount_received}
                currency={t.currency_received}
                usd={t.usd_received}
              />
              <td>{formatPayment(t.format)}</td>
              <td>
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

/** Who received it, noted when the money stayed with the client. */
function Recipient({ view, txn }: { view: GameView; txn: TxnView }) {
  const note = ownAccountNote(view, txn);
  return (
    <td>
      {accountName(view, txn.to)}
      {note !== null && <span className="sub">{note}</span>}
    </td>
  );
}

/** An amount in its own currency, with its USD equivalent under it. */
function Amount({ amount, currency, usd }: { amount: number; currency: Currency; usd: number }) {
  const equivalent = usdEquivalent(usd, currency);
  return (
    <td className="amount">
      {formatAmount(amount, currency)}
      {equivalent !== null && <span className="sub">{equivalent}</span>}
    </td>
  );
}
