// Alerts as the player reads them (PRD §3.7–3.8): each client's list, the words of a rationale,
// and the alerts behind a transaction. The server decides every alert and its numbers; this only
// orders and words what the view holds.
import type { AlertRule } from "../api/generated/AlertRule";
import type { AlertUpdateView } from "../api/generated/AlertUpdateView";
import type { AlertView } from "../api/generated/AlertView";
import type { ClientId } from "../api/generated/ClientId";
import type { GameView } from "../api/generated/GameView";
import type { Rationale } from "../api/generated/Rationale";
import type { TxnView } from "../api/generated/TxnView";
import { formatAmount, formatTime } from "../format";

const RULE: Record<AlertRule, string> = {
  rapid_movement: "Rapid movement of funds",
};

export function ruleName(rule: AlertRule): string {
  return RULE[rule];
}

/** "New" on the day an alert opened, "Updated" on a later day it grew; else nothing. */
export type AlertMarker = "new" | "updated" | null;

/** Where an alert stands: its latest update, and its marker on `day`. */
export function latestUpdate(alert: AlertView): AlertUpdateView {
  return alert.updates[alert.updates.length - 1]!;
}

export function marker(alert: AlertView, day: number): AlertMarker {
  const last = latestUpdate(alert);
  if (last.day !== day) return null;
  return last.change === "opened" ? "new" : "updated";
}

/** The client's alerts in the view, most recently updated first. The sort is stable, so ties
 * keep the server's order: rulebook order, then the order they opened. */
export function clientAlerts(view: GameView, client: ClientId): AlertView[] {
  const at = (a: AlertView) => {
    const last = latestUpdate(a);
    return last.day * 1440 + last.minute;
  };
  return view.alerts.filter((a) => a.client === client).sort((a, b) => at(b) - at(a));
}

/** Every transaction the alert holds so far, in the order its updates added them. */
export function alertTxnIds(alert: AlertView): string[] {
  return alert.updates.flatMap((u) => u.txns);
}

/** The measured numbers against the rule, in words. */
export function rationaleText(rationale: Rationale): string {
  switch (rationale.rule) {
    case "rapid_movement": {
      const share = percent(rationale.share_out);
      const days =
        rationale.window_from === rationale.window_to
          ? `day ${rationale.window_to}`
          : `days ${rationale.window_from}–${rationale.window_to}`;
      return (
        `${share} of ${formatAmount(rationale.money_in_usd, "USD")} received went out ` +
        `within ${days} (rule: ${percent(rationale.min_share_out)}, ` +
        `with at least ${formatAmount(rationale.min_money_in_usd, "USD")} in)`
      );
    }
  }
}

/** The window the alert covers so far, its last update and how many transactions it holds. */
export function alertMeta(alert: AlertView): string {
  const first = alert.updates[0]!.rationale.window_from;
  const last = latestUpdate(alert);
  const count = alertTxnIds(alert).length;
  const change = last.change === "opened" ? "opened" : "updated";
  return (
    `Days ${first}–${last.rationale.window_to} · ${change} day ${last.day}, ` +
    `${formatTime(last.minute)} · ${count} transaction${count === 1 ? "" : "s"}`
  );
}

/** The alerts holding the transaction, in the view's order. */
export function alertsOf(view: GameView, txn: TxnView): AlertView[] {
  return view.alerts.filter((a) => txn.alerts.includes(a.id));
}

/** A whole percentage, as a rationale states it. */
function percent(share: number): string {
  return `${Math.round(share * 100)}%`;
}
