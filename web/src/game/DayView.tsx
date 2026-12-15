import { type ReactNode, useState } from "react";
import { CaseLine } from "./CaseLine";
import type { ClientId } from "../api/generated/ClientId";
import type { ClientView } from "../api/generated/ClientView";
import type { GameView } from "../api/generated/GameView";
import type { TxnId } from "../api/generated/TxnId";
import type { TxnView } from "../api/generated/TxnView";
import type { Currency } from "../api/generated/Currency";
import {
  accountName,
  capitalise,
  formatAmount,
  formatPayment,
  formatTime,
  ownAccountNote,
  usdEquivalent,
} from "../format";
import { ClientCard } from "./ClientCard";
import { ClientTabs } from "./ClientTabs";
import { SarBanner } from "./SarBanner";
import { ClientGraph } from "./ClientGraph";
import { clientDaily, clientTransactions, lastDay } from "./clients";
import { DayWindowControl } from "./DayWindowControl";
import { MoneyChart } from "./MoneyChart";
import { type DayWindow, through, windowView } from "./window";

/** The case header, the day, the actions, the morning banner, the client tabs. `sarAction` gives
 * the open client's File SAR, if it can get one. `open` is the open tab; none, or one the view
 * doesn't have, is the first. */
export function DayView({
  view,
  actions,
  sarAction,
  open,
  onOpen,
}: {
  view: GameView;
  actions: ReactNode;
  sarAction: (client: ClientView) => ReactNode;
  open: ClientId | undefined;
  onOpen: (client: ClientId) => void;
}) {
  const { status } = view;
  const client = view.clients.find((c) => c.id === open) ?? view.clients[0];
  // The day window is view state: it moves the panel's graph, chart and table, not the game.
  const [win, setWin] = useState<DayWindow | null>(null);
  const today = view.facts.days.length;
  const n = through(win, today);
  const shown = windowView(view, n);
  const moveTo = (day: number) => setWin({ through: day, setOn: today });
  return (
    <main>
      <CaseLine header={view.case} day={status.state === "playing" ? status.day : null} />
      {status.state === "playing" && (
        <div className="inline-row">
          <h2>
            Day {status.day} · {capitalise(status.weekday)}
          </h2>
          <span>{status.sars_left === 1 ? "1 SAR left" : `${status.sars_left} SARs left`}</span>
        </div>
      )}
      {actions}
      <SarBanner view={view} />
      {client && (
        <>
          <ClientTabs
            clients={view.clients}
            cleared={view.cleared}
            open={client.id}
            onOpen={onOpen}
          />
          <div role="tabpanel" id="client-panel" aria-labelledby={`tab-${client.id}`}>
            <ClientCard
              client={client}
              cleared={view.cleared.includes(client.id)}
              actions={sarAction(client)}
            />
            <DayWindowControl days={view.facts.days} through={n} today={today} onChange={moveTo} />
            <ClientGraph key={client.id} view={shown} client={client} day={lastDay(shown)} />
            <div className="chart-table">
              <MoneyChart days={clientDaily(shown, client.id)} selected={n} onPick={moveTo} />
              <TxnTable view={shown} transactions={clientTransactions(shown, client)} />
            </div>
          </div>
        </>
      )}
    </main>
  );
}

export function EndDayButton({ onEndDay, disabled }: { onEndDay: () => void; disabled: boolean }) {
  return (
    <button onClick={onEndDay} disabled={disabled}>
      End day
    </button>
  );
}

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
