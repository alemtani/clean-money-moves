// The raw transaction feed of one client: its filters and its order. Built only from the view; nothing here decides a game rule.
import type { AccountId } from "../api/generated/AccountId";
import type { ClientView } from "../api/generated/ClientView";
import type { Currency } from "../api/generated/Currency";
import type { GameView } from "../api/generated/GameView";
import type { PaymentFormat } from "../api/generated/PaymentFormat";
import type { TxnView } from "../api/generated/TxnView";
import { accountName, formatPayment } from "../format";

/** Paid into the client, paid out by it, or moved between its own accounts. */
export type Direction = "in" | "out" | "own";

export type FeedFilter = {
  direction: Direction | null;
  format: PaymentFormat | null;
  /** Matches the currency paid or the currency received. */
  currency: Currency | null;
  counterparty: AccountId | null;
  /** Only transactions in an alert. */
  alerted: "alerted" | null;
};

export const NO_FILTER: FeedFilter = {
  direction: null,
  format: null,
  currency: null,
  counterparty: null,
  alerted: null,
};

export function directionOf(client: ClientView, txn: TxnView): Direction {
  const mine = (id: AccountId) => client.accounts.some((a) => a.id === id);
  return mine(txn.from) ? (mine(txn.to) ? "own" : "out") : "in";
}

/** The other side of a transaction; for a move between own accounts, the receiving account. */
export function counterpartyOf(direction: Direction, txn: TxnView): AccountId {
  return direction === "in" ? txn.from : txn.to;
}

/** The transactions the filter lets through, in their order. */
export function filterFeed(client: ClientView, txns: TxnView[], filter: FeedFilter): TxnView[] {
  return txns.filter((t) => {
    const direction = directionOf(client, t);
    return (
      (filter.direction === null || filter.direction === direction) &&
      (filter.format === null || filter.format === t.format) &&
      (filter.currency === null ||
        filter.currency === t.currency_paid ||
        filter.currency === t.currency_received) &&
      (filter.counterparty === null || filter.counterparty === counterpartyOf(direction, t)) &&
      (filter.alerted === null || t.alerts.length > 0)
    );
  });
}

/** What the filter menus offer: the formats, currencies and counterparties in the client's
 * transactions, in order of first use. Moves between its own accounts name no counterparty. */
export function filterOptions(
  view: GameView,
  client: ClientView,
  txns: TxnView[],
): {
  formats: PaymentFormat[];
  currencies: Currency[];
  counterparties: { id: AccountId; name: string }[];
} {
  const others = txns
    .map((t) => [directionOf(client, t), t] as const)
    .filter(([direction]) => direction !== "own")
    .map(([direction, t]) => counterpartyOf(direction, t));
  return {
    formats: [...new Set(txns.map((t) => t.format))],
    currencies: [...new Set(txns.flatMap((t) => [t.currency_paid, t.currency_received]))],
    counterparties: [...new Set(others)].map((id) => ({ id, name: accountName(view, id) })),
  };
}

/** A raw feed column to sort by. */
export type SortKey = "day" | "time" | "from" | "to" | "paid" | "received" | "format" | "reference";
export type FeedSort = { key: SortKey; descending: boolean };
/** The raw feed's own order: the latest day first, in time order within a day. */
export const LATEST_FIRST: FeedSort = { key: "day", descending: true };

/** The transactions sorted by one column; ties keep the latest-first order. Amounts sort by
 * their value in the home currency, so currencies compare; names, formats and references as shown. */
export function sortTxns(view: GameView, txns: TxnView[], sort: FeedSort): TxnView[] {
  // The server sends (day, minute, ID) order; a stable sort on day alone keeps it within a day.
  const latestFirst = [...txns].sort((a, b) => b.day - a.day);
  if (sort.key === "day" && sort.descending) return latestFirst;
  const value = sortValue(view, sort.key);
  const sign = sort.descending ? -1 : 1;
  return latestFirst.sort((a, b) => {
    const [x, y] = [value(a), value(b)];
    return sign * (typeof x === "number" ? x - (y as number) : x.localeCompare(y as string));
  });
}

function sortValue(view: GameView, key: SortKey): (t: TxnView) => number | string {
  switch (key) {
    case "day":
      return (t) => t.day;
    case "time":
      return (t) => t.minute;
    case "from":
      return (t) => accountName(view, t.from);
    case "to":
      return (t) => accountName(view, t.to);
    case "paid":
      return (t) => t.home_paid;
    case "received":
      return (t) => t.home_received;
    case "format":
      return (t) => formatPayment(t.format);
    case "reference":
      return (t) => t.reference;
  }
}
