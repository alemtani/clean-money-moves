// Who a client deals with: one row per counterparty over every day in the view, which is what
// the player reads a client by. Built only from the view; new counterparties come from the
// server's facts.
import type { AccountId } from "../api/generated/AccountId";
import type { AlertView } from "../api/generated/AlertView";
import type { ClientView } from "../api/generated/ClientView";
import type { Currency } from "../api/generated/Currency";
import type { GameView } from "../api/generated/GameView";
import type { TxnView } from "../api/generated/TxnView";
import { accountName } from "../format";
import { alertTxnIds, latestUpdate } from "./alerts";
import { clientTransactions } from "./clients";
import { account } from "./counterparties";
import { counterpartyOf, type Direction, directionOf } from "./feed";

/** What moved one way, on the client's side, in the bank's home currency. */
export type Total = { direction: Direction; value: number };

export type CounterpartyRow = {
  /** The counterparty's account, or "own" for moves between the client's own accounts. */
  key: string;
  name: string;
  bank: string | null;
  /** The payments the row adds up, latest first: since day 1, or those an alert measured. */
  payments: TxnView[];
  /** How many of them are on the day shown. */
  today: number;
  /** Money in, then money out, whichever there is; or the money moved between own accounts. */
  totals: Total[];
  /** First seen with this client on the day shown, or within the days an alert measured. */
  isNew: boolean;
};

/** The client's counterparties through `day`, most recently active first: those with a payment
 * on `day`, and the rest. The view's transactions come in (day, minute) order. */
export function counterpartyList(
  view: GameView,
  client: ClientView,
  day: number,
): { today: CounterpartyRow[]; quiet: CounterpartyRow[] } {
  const rows = groupRows(view, client, clientTransactions(view, client), day, (seen) => seen === day);
  return { today: rows.filter((r) => r.today > 0), quiet: rows.filter((r) => r.today === 0) };
}

/** Who an alert counted over the days it last measured, most money first: those who first
 * appeared in those days, and those seen before. Everyone first appears on day 1, so nobody is
 * new on it. */
export function alertParties(
  view: GameView,
  client: ClientView,
  alert: AlertView,
): { fresh: CounterpartyRow[]; known: CounterpartyRow[] } {
  const { day, rationale } = latestUpdate(alert);
  const held = new Set(alertTxnIds(alert));
  const counted = clientTransactions(view, client).filter(
    (t) => held.has(t.id) && t.day >= rationale.window_from,
  );
  const rows = groupRows(
    view,
    client,
    counted,
    day,
    (seen) => seen > 1 && seen >= rationale.window_from,
  ).sort((a, b) => moved(b) - moved(a));
  return { fresh: rows.filter((r) => r.isNew), known: rows.filter((r) => !r.isNew) };
}

/** One row per counterparty in `txns`, which come in (day, minute) order: the most recently active
 * first. `isNew` says whether a first appearance on a day makes a counterparty new. */
function groupRows(
  view: GameView,
  client: ClientView,
  txns: TxnView[],
  day: number,
  isNew: (firstSeen: number) => boolean,
): CounterpartyRow[] {
  const groups = new Map<string, TxnView[]>();
  for (const t of [...txns].reverse()) {
    const direction = directionOf(client, t);
    const key = direction === "own" ? "own" : counterpartyOf(direction, t);
    groups.set(key, [...(groups.get(key) ?? []), t]);
  }
  const fresh = new Set(
    view.facts.first_seen
      .filter((f) => f.client === client.id && isNew(f.day))
      .map((f) => f.counterparty),
  );
  // A group is made at its latest payment, so the rows are already in order.
  return [...groups].map(([key, payments]) => ({
    key,
    ...(key === "own" ? { name: "Own accounts", bank: null } : named(view, key)),
    payments,
    today: payments.filter((t) => t.day === day).length,
    totals: totals(client, payments),
    isNew: fresh.has(key),
  }));
}

function moved(row: CounterpartyRow): number {
  return row.totals.reduce((sum, t) => sum + t.value, 0);
}

function named(view: GameView, id: AccountId): { name: string; bank: string } {
  return { name: accountName(view, id), bank: account(view, id).bank };
}

/** What the payments add up to: in, then out, then between own accounts, whichever there is. */
export function totals(client: ClientView, payments: TxnView[]): Total[] {
  return (["in", "out", "own"] as const).flatMap((direction) => {
    const mine = payments.filter((t) => directionOf(client, t) === direction);
    if (mine.length === 0) return [];
    return [{ direction, value: mine.reduce((sum, t) => sum + clientSide(direction, t).home, 0) }];
  });
}

/** A payment as the client's account shows it: received when paid in, else paid. */
export function clientSide(
  direction: Direction,
  t: TxnView,
): { value: number; currency: Currency; home: number } {
  return direction === "in"
    ? { value: t.amount_received, currency: t.currency_received, home: t.home_received }
    : { value: t.amount_paid, currency: t.currency_paid, home: t.home_paid };
}
