import type { ClientId } from "../api/generated/ClientId";
import type { ClientView } from "../api/generated/ClientView";
import type { DailyTotals } from "../api/generated/DailyTotals";
import type { GameView } from "../api/generated/GameView";
import type { TxnView } from "../api/generated/TxnView";

/** The view's released transactions with either side in one of this client's accounts. */
export function clientTransactions(view: GameView, client: ClientView): TxnView[] {
  const accounts = new Set(client.accounts.map((a) => a.id));
  return view.transactions.filter((t) => accounts.has(t.from) || accounts.has(t.to));
}

/** The view's latest day: the current day, or the day window's last day. */
export function lastDay(view: GameView): number {
  return view.facts.days.at(-1)?.day ?? 1;
}

/** A client's daily totals from the view's facts, day 1 first. */
export function clientDaily(view: GameView, id: ClientId): DailyTotals[] {
  return view.facts.daily.find((c) => c.client === id)?.days ?? [];
}
