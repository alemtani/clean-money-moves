import type { Action } from "../api/generated/Action";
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

/** A client's name from the view, by ID: an open client's, or a resolved one's. */
export function clientName(view: GameView, id: ClientId): string {
  return (
    view.clients.find((c) => c.id === id)?.name ??
    view.resolved.find((r) => r.client === id)?.name ??
    id
  );
}

/** What a tab says when its action was refused as stale (`412`): the game moved on elsewhere. */
export function staleNotice(action: Action): string {
  const what = action.type === "end_day" ? "End day" : "Give up";
  return `This game moved on in another tab. Your ${what} wasn't applied.`;
}

/** A client's daily totals from the view's facts, day 1 first. */
export function clientDaily(view: GameView, id: ClientId): DailyTotals[] {
  return view.facts.daily.find((c) => c.client === id)?.days ?? [];
}

/** The client whose tab is open: the one named, or the first if it's none or no longer open. */
export function openClient(view: GameView, open: ClientId | undefined): ClientView | undefined {
  return view.clients.find((c) => c.id === open) ?? view.clients[0];
}
