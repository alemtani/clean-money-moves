// The transaction feed of one client, grouped by counterparty within each day (DECISIONS.md:
// grouping, not truncation). Built only from the view; nothing here decides a game rule.
import type { AccountId } from "../api/generated/AccountId";
import type { ClientView } from "../api/generated/ClientView";
import type { Currency } from "../api/generated/Currency";
import type { DailyTotals } from "../api/generated/DailyTotals";
import type { GameView } from "../api/generated/GameView";
import type { PaymentFormat } from "../api/generated/PaymentFormat";
import type { TxnView } from "../api/generated/TxnView";
import type { Weekday } from "../api/generated/Weekday";
import { accountName, formatPayment } from "../format";

/** Rows per client per day before the rest collapse into "+N more" (DECISIONS.md default). */
export const ROWS_PER_DAY = 10;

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

/** One counterparty's payments one way on one day of a client. */
export type FeedRow = {
  key: string;
  day: number;
  direction: Direction;
  /** The other side; for "own", the receiving account. */
  counterparty: AccountId;
  /** In time order. */
  txns: TxnView[];
  /** On the client's side (received in, paid out); in USD when the currencies differ. */
  total: { value: number; currency: Currency };
  usd: number;
  /** The currencies behind the total, distinct, in order of first use. */
  currencies: Currency[];
  /** Distinct, in order of first use. */
  formats: PaymentFormat[];
  /** Minutes of the first and the last payment. */
  first: number;
  last: number;
  /** The counterparty's first appearance for this client is this row's day (`facts.first_seen`). */
  firstSeen: boolean;
};

export type FeedDay = {
  day: number;
  weekday: Weekday;
  /** The day's totals in USD: the server's `facts.daily` unfiltered, else the sums of the day's
   * rows, in and out; moves between own accounts count as neither. */
  inUsd: number;
  outUsd: number;
  rows: FeedRow[];
};

export function directionOf(client: ClientView, txn: TxnView): Direction {
  const mine = (id: AccountId) => client.accounts.some((a) => a.id === id);
  return mine(txn.from) ? (mine(txn.to) ? "own" : "out") : "in";
}

/** The other side of a transaction; for a move between own accounts, the receiving account. */
function counterpartyOf(direction: Direction, txn: TxnView): AccountId {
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

/** Every day of the view, latest first, each with one row per counterparty and direction, in
 * order of the row's first payment. `txns` come in the server's (day, minute, ID) order. When
 * `filtered`, a day's totals are its rows' and a day with no rows is left out. */
export function groupFeed(
  view: GameView,
  client: ClientView,
  txns: TxnView[],
  filtered: boolean = false,
): FeedDay[] {
  const totals = view.facts.daily.find((d) => d.client === client.id)?.days ?? [];
  const firstDay = new Map(
    view.facts.first_seen.filter((f) => f.client === client.id).map((f) => [f.counterparty, f.day]),
  );
  const days = [...view.facts.days].reverse().map(({ day, weekday }) => {
    const groups = new Map<string, TxnView[]>();
    for (const t of txns.filter((t) => t.day === day)) {
      const direction = directionOf(client, t);
      const key = `${day}:${direction}:${counterpartyOf(direction, t)}`;
      groups.set(key, [...(groups.get(key) ?? []), t]);
    }
    const rows = [...groups].map(([key, group]) => feedRow(client, key, group, firstDay));
    const server = totals.find((d) => d.day === day);
    return { day, weekday, ...(filtered ? rowTotals(rows) : serverTotals(server)), rows };
  });
  return filtered ? days.filter((d) => d.rows.length > 0) : days;
}

function serverTotals(day: DailyTotals | undefined): { inUsd: number; outUsd: number } {
  return { inUsd: day?.money_in_usd ?? 0, outUsd: day?.money_out_usd ?? 0 };
}

/** Money in and out of the rows shown; moves between own accounts count as neither. */
function rowTotals(rows: FeedRow[]): { inUsd: number; outUsd: number } {
  const sum = (direction: Direction) =>
    rows.filter((r) => r.direction === direction).reduce((usd, r) => usd + r.usd, 0);
  return { inUsd: sum("in"), outUsd: sum("out") };
}

function feedRow(
  client: ClientView,
  key: string,
  txns: TxnView[],
  firstDay: Map<AccountId, number>,
): FeedRow {
  const first = txns[0]!;
  const direction = directionOf(client, first);
  const counterparty = counterpartyOf(direction, first);
  const sides = txns.map((t) =>
    direction === "in"
      ? { value: t.amount_received, currency: t.currency_received, usd: t.usd_received }
      : { value: t.amount_paid, currency: t.currency_paid, usd: t.usd_paid },
  );
  const usd = sides.reduce((sum, s) => sum + s.usd, 0);
  const one = sides.every((s) => s.currency === sides[0]!.currency);
  return {
    key,
    day: first.day,
    direction,
    counterparty,
    txns,
    total: one
      ? { value: sides.reduce((sum, s) => sum + s.value, 0), currency: sides[0]!.currency }
      : { value: usd, currency: "USD" },
    usd,
    currencies: [...new Set(sides.map((s) => s.currency))],
    formats: [...new Set(txns.map((t) => t.format))],
    first: first.minute,
    last: txns[txns.length - 1]!.minute,
    firstSeen: direction !== "own" && firstDay.get(counterparty) === first.day,
  };
}

/** The rows a day shows: all of them once expanded, else the first `limit`, and how many more. */
export function visibleRows(
  rows: FeedRow[],
  expanded: boolean,
  limit: number = ROWS_PER_DAY,
): { shown: FeedRow[]; more: number } {
  if (expanded || rows.length <= limit) return { shown: rows, more: 0 };
  return { shown: rows.slice(0, limit), more: rows.length - limit };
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
 * their USD value, so currencies compare; names, formats and references as shown. */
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
      return (t) => t.usd_paid;
    case "received":
      return (t) => t.usd_received;
    case "format":
      return (t) => formatPayment(t.format);
    case "reference":
      return (t) => t.reference;
  }
}
