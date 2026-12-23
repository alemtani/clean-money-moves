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
import { formatAmount, formatShort, formatTime } from "../format";

const RULE: Record<AlertRule, string> = {
  rapid_movement: "Rapid movement of funds",
  funnel_in: "Funnel in",
  funnel_out: "Funnel out",
  above_expected_profile: "Activity above expected profile",
  change_from_previous: "Change from previous activity",
  similar_amounts: "Same or similar amounts",
  round_amounts: "Round amounts",
  foreign_activity: "Foreign activity",
};

export function ruleName(rule: AlertRule): string {
  return RULE[rule];
}

/** What each rule looks for. The thresholds are in the rationale, never here. */
const MEANING: Record<AlertRule, string> = {
  rapid_movement: "Most of the money that came in went out again within days.",
  funnel_in: "Many senders within a few days, most of them new.",
  funnel_out: "Many recipients within a few days, most of them new.",
  above_expected_profile: "A day well above what the client's card says.",
  change_from_previous: "A day several times the client's own average.",
  similar_amounts: "Several payments of nearly the same size within days.",
  round_amounts: "Several payments in whole thousands within days.",
  foreign_activity: "A day with several times the usual foreign currency.",
};

export function ruleMeaning(rule: AlertRule): string {
  return MEANING[rule];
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

/** The alerts opened or updated on `day`, apart from those last updated before it. */
export function splitByDay(
  alerts: AlertView[],
  day: number,
): { today: AlertView[]; earlier: AlertView[] } {
  return {
    today: alerts.filter((a) => latestUpdate(a).day === day),
    earlier: alerts.filter((a) => latestUpdate(a).day !== day),
  };
}

/** Every transaction the alert holds so far, in the order its updates added them. */
export function alertTxnIds(alert: AlertView): string[] {
  return alert.updates.flatMap((u) => u.txns);
}

/** What an alert measured, in one short line; `rationaleText` has the exact numbers and the rule. */
export function shortText(rationale: Rationale): string {
  const days = count(rationale.window_to - rationale.window_from + 1, "day");
  switch (rationale.rule) {
    case "rapid_movement":
      return (
        `${short(rationale.money_in_usd)} came in, ` +
        `${short(rationale.money_out_usd)} went straight out`
      );
    case "funnel_in":
      return `${count(rationale.senders, "sender")} in ${days}, ${rationale.new_senders} new`;
    case "funnel_out":
      return (
        `${count(rationale.recipients, "recipient")} in ${days}, ` +
        `${rationale.new_recipients} new`
      );
    case "above_expected_profile": {
      const over = (amount: number, expected: number, way: string) =>
        `${short(amount)} ${way}, ${short(expected)} expected`;
      return [
        ...(rationale.in_over
          ? [over(rationale.money_in_usd, rationale.expected_in_usd, "in")]
          : []),
        ...(rationale.out_over
          ? [over(rationale.money_out_usd, rationale.expected_out_usd, "out")]
          : []),
      ].join("; ");
    }
    case "change_from_previous":
      return (
        `${short(rationale.volume_usd)} moved, ` +
        usualDay(rationale.volume_usd, rationale.previous_average_usd)
      );
    case "similar_amounts": {
      const [low, high] = [short(rationale.lowest_usd), short(rationale.highest_usd)];
      const size = low === high ? low : `${low} to ${high}`;
      return `${count(rationale.count, "payment")} ${rationale.direction}, ${size} each`;
    }
    case "round_amounts":
      return `${count(rationale.count, "payment")} in round thousands`;
    case "foreign_activity":
      return (
        `${short(rationale.foreign_usd)} in foreign currency, ` +
        usualDay(rationale.foreign_usd, rationale.previous_average_usd)
      );
  }
}

/** The measured numbers against the rule, in words. */
export function rationaleText(rationale: Rationale): string {
  const days = span(rationale.window_from, rationale.window_to);
  switch (rationale.rule) {
    case "rapid_movement":
      return (
        `${percent(rationale.share_out)} of ${usd(rationale.money_in_usd)} received went out ` +
        `within ${days} (rule: ${percent(rationale.min_share_out)}, ` +
        `with at least ${usd(rationale.min_money_in_usd)} in)`
      );
    case "funnel_in":
      return (
        `${count(rationale.senders, "sender")} on ${days}, ${rationale.new_senders} of them new ` +
        `(rule: ${rationale.min_senders} senders, ${rationale.min_new} of them new)`
      );
    case "funnel_out":
      return (
        `${count(rationale.recipients, "recipient")} on ${days}, ` +
        `${rationale.new_recipients} of them new ` +
        `(rule: ${rationale.min_recipients} recipients, ${rationale.min_new} of them new)`
      );
    case "above_expected_profile": {
      const over = (amount: number, expected: number, way: string) =>
        `${usd(amount)} ${way} on ${days}, against the card's ${usd(expected)} a day`;
      const parts = [
        rationale.in_over ? over(rationale.money_in_usd, rationale.expected_in_usd, "in") : null,
        rationale.out_over
          ? over(rationale.money_out_usd, rationale.expected_out_usd, "out")
          : null,
      ].filter((p) => p !== null);
      return `${parts.join("; ")} (rule: over ${percent(rationale.max_share)})`;
    }
    case "change_from_previous":
      return (
        `${usd(rationale.volume_usd)} in and out on ${days}, ` +
        `${against(rationale.volume_usd, rationale.previous_average_usd)} ` +
        `(rule: ${times(rationale.min_multiple)}, at least ${usd(rationale.min_volume_usd)})`
      );
    case "similar_amounts":
      return (
        `${count(rationale.count, "payment")} ${rationale.direction} from ` +
        `${usd(rationale.lowest_usd)} to ${usd(rationale.highest_usd)} on ${days}, ` +
        `${usd(rationale.total_usd)} together (rule: ${rationale.min_count} within ` +
        `${percent(rationale.max_spread)} of each other, at least ${usd(rationale.min_total_usd)})`
      );
    case "round_amounts":
      return (
        `${count(rationale.count, "payment")} in exact multiples of ` +
        `${rationale.unit.toLocaleString("en-US")} on ${days} (rule: ${rationale.min_count})`
      );
    case "foreign_activity":
      return (
        `${usd(rationale.foreign_usd)} in foreign currencies on ${days}, ` +
        `${against(rationale.foreign_usd, rationale.previous_average_usd)} ` +
        `(rule: ${times(rationale.min_multiple)}, at least ${usd(rationale.min_foreign_usd)})`
      );
  }
}

/** "day 3" or "days 2–4". */
function span(from: number, to: number): string {
  return from === to ? `day ${to}` : `days ${from}–${to}`;
}

function usd(amount: number): string {
  return formatAmount(amount, "USD");
}

function short(amount: number): string {
  return formatShort(amount, "USD");
}

/** A day's amount as a multiple of the average day before it: "15×", or "4.4×" under ten. */
function usualDay(amount: number, average: number): string {
  if (average === 0) return "none before";
  const multiple = (amount / average).toLocaleString("en-GB", {
    maximumFractionDigits: amount / average < 10 ? 1 : 0,
  });
  return `${multiple}× its usual day`;
}

/** "1 sender", "6 senders". */
function count(n: number, noun: string): string {
  return `${n} ${noun}${n === 1 ? "" : "s"}`;
}

/** A multiple to one decimal place, as "3.0×". */
function times(multiple: number): string {
  return `${multiple.toFixed(1)}×`;
}

/** A day's amount against the daily average before it, or against nothing at all. */
function against(amount: number, average: number): string {
  return average === 0
    ? "with none on the days before"
    : `${times(amount / average)} the ${usd(average)} daily average before it`;
}

/** The window the alert covers so far, its last update and how many transactions it holds. */
export function alertMeta(alert: AlertView): string {
  const first = alert.updates[0]!.rationale.window_from;
  const last = latestUpdate(alert);
  const held = alertTxnIds(alert).length;
  const change = last.change === "opened" ? "opened" : "updated";
  const days = span(first, last.rationale.window_to);
  return (
    `${days.charAt(0).toUpperCase()}${days.slice(1)} · ${change} day ${last.day}, ` +
    `${formatTime(last.minute)} · ${count(held, "transaction")}`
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
