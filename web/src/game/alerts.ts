// Alerts as the player reads them (PRD §3.7–3.8): each client's list, the words of a rationale,
// and the payments a day's alerts single out. The server decides every alert and its numbers; this only
// orders and words what the view holds.
import type { AlertRule } from "../api/generated/AlertRule";
import type { AlertUpdateView } from "../api/generated/AlertUpdateView";
import type { AlertView } from "../api/generated/AlertView";
import type { ClientId } from "../api/generated/ClientId";
import type { Currency } from "../api/generated/Currency";
import type { GameView } from "../api/generated/GameView";
import type { Rationale } from "../api/generated/Rationale";
import type { TxnId } from "../api/generated/TxnId";
import { formatShort, formatTime } from "../format";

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
  funnel_in: "Many senders within a few days, several of them first-timers.",
  funnel_out: "Many recipients within a few days, several of them first-timers.",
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

/** What an alert measured, in one short line; `rationaleText` has the days and the rule.
 * The server gives every amount in the bank's `home` currency. */
export function shortText(rationale: Rationale, home: Currency): string {
  const short = (amount: number) => formatShort(amount, home);
  const days = count(rationale.window_to - rationale.window_from + 1, "day");
  switch (rationale.rule) {
    case "rapid_movement":
      return (
        `${short(rationale.money_in_home)} came in, ` +
        `${short(rationale.money_out_home)} went straight out`
      );
    case "funnel_in":
      return (
        `${count(rationale.senders, "sender")} in ${days}, ` +
        firstTimers(rationale.new_senders, rationale.new_today)
      );
    case "funnel_out":
      return (
        `${count(rationale.recipients, "recipient")} in ${days}, ` +
        firstTimers(rationale.new_recipients, rationale.new_today)
      );
    case "above_expected_profile": {
      const over = (amount: number, expected: number, way: string) =>
        `${short(amount)} ${way}, ${short(expected)} expected`;
      return [
        ...(rationale.in_over
          ? [over(rationale.money_in_home, rationale.expected_in_home, "in")]
          : []),
        ...(rationale.out_over
          ? [over(rationale.money_out_home, rationale.expected_out_home, "out")]
          : []),
      ].join("; ");
    }
    case "change_from_previous":
      return (
        `${short(rationale.volume_home)} moved, ` +
        usualDay(rationale.volume_home, rationale.previous_average_home)
      );
    case "similar_amounts": {
      const size = sizeEach(rationale.lowest_home, rationale.highest_home, short);
      return `${count(rationale.count, "payment")} ${rationale.direction}, ${size}`;
    }
    case "round_amounts":
      return `${count(rationale.count, "payment")} in round thousands`;
    case "foreign_activity":
      return (
        `${short(rationale.foreign_home)} in foreign currency (${rationale.currencies.join(", ")}), ` +
        usualDay(rationale.foreign_home, rationale.previous_average_home)
      );
  }
}

/** The measured numbers against the rule, in words, in the bank's `home` currency. Amounts are
 * rounded; the payments listed under the alert have the exact ones. */
export function rationaleText(rationale: Rationale, home: Currency): string {
  const short = (amount: number) => formatShort(amount, home);
  const against = (amount: number, average: number) =>
    average === 0
      ? "with none on the days before"
      : `${times(amount / average)} the ${short(average)} daily average before it`;
  const days = span(rationale.window_from, rationale.window_to);
  switch (rationale.rule) {
    case "rapid_movement":
      return (
        `${sentOut(rationale, days, short)} (rule: ${percent(rationale.min_share_out)}, ` +
        `with at least ${short(rationale.min_money_in_home)} in)`
      );
    case "funnel_in":
      return (
        `${count(rationale.senders, "sender")} on ${days}, ` +
        `${firstTimers(rationale.new_senders, rationale.new_today)} ` +
        `(rule: ${rationale.min_senders} senders, ${rationale.min_new} first-timers)`
      );
    case "funnel_out":
      return (
        `${count(rationale.recipients, "recipient")} on ${days}, ` +
        `${firstTimers(rationale.new_recipients, rationale.new_today)} ` +
        `(rule: ${rationale.min_recipients} recipients, ${rationale.min_new} first-timers)`
      );
    case "above_expected_profile": {
      const over = (amount: number, expected: number, way: string) =>
        `${short(amount)} ${way} on ${days}, against the card's ${short(expected)} a day`;
      const parts = [
        rationale.in_over ? over(rationale.money_in_home, rationale.expected_in_home, "in") : null,
        rationale.out_over
          ? over(rationale.money_out_home, rationale.expected_out_home, "out")
          : null,
      ].filter((p) => p !== null);
      return `${parts.join("; ")} (rule: over ${percent(rationale.max_share)})`;
    }
    case "change_from_previous":
      return (
        `${short(rationale.volume_home)} in and out on ${days}, ` +
        `${against(rationale.volume_home, rationale.previous_average_home)} ` +
        `(rule: ${times(rationale.min_multiple)}, at least ${short(rationale.min_volume_home)})`
      );
    case "similar_amounts": {
      const size = sizeEach(rationale.lowest_home, rationale.highest_home, short);
      return (
        `${count(rationale.count, "payment")} ${rationale.direction}, ${size}, on ${days}, ` +
        `${short(rationale.total_home)} together (rule: ${rationale.min_count} within ` +
        `${percent(rationale.max_spread)} of each other, at least ${short(rationale.min_total_home)})`
      );
    }
    case "round_amounts":
      return (
        `${count(rationale.count, "payment")} in exact multiples of ` +
        `${rationale.unit.toLocaleString("en-US")} on ${days} (rule: ${rationale.min_count})`
      );
    case "foreign_activity":
      return (
        `${short(rationale.foreign_home)} in foreign currencies (${rationale.currencies.join(", ")}) on ${days}, ` +
        `${against(rationale.foreign_home, rationale.previous_average_home)} ` +
        `(rule: ${times(rationale.min_multiple)}, at least ${short(rationale.min_foreign_home)})`
      );
  }
}

/** How much of the money in went out: a percentage, or a multiple once it's over 100%, where a
 * percentage stops reading as a share. */
function sentOut(
  r: Extract<Rationale, { rule: "rapid_movement" }>,
  days: string,
  short: (amount: number) => string,
): string {
  if (Math.round(r.share_out * 100) <= 100)
    return `${percent(r.share_out)} of ${short(r.money_in_home)} received went out within ${days}`;
  const multiple = r.share_out.toLocaleString("en-GB", { maximumSignificantDigits: 3 });
  return (
    `${multiple}× as much went out as came in within ${days}: ` +
    `${short(r.money_in_home)} in, ${short(r.money_out_home)} out`
  );
}

/** How many a funnel dealt with for the first time, and how many of those on its last day: "4 of
 * them first-timers, 1 today". */
function firstTimers(all: number, today: number): string {
  const which = today === 0 ? "none" : today === all ? "all" : today;
  return `${all} of them first-timers, ${which} today`;
}

/** "£2.8k each", or "£2.7k to £2.84k each" once rounding shows a range. */
function sizeEach(lowest: number, highest: number, short: (amount: number) => string): string {
  const [low, high] = [short(lowest), short(highest)];
  return low === high ? `${low} each` : `${low} to ${high} each`;
}

/** "day 3" or "days 2–4". */
function span(from: number, to: number): string {
  return from === to ? `day ${to}` : `days ${from}–${to}`;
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

/** The days the alert last measured, when that was, and how many transactions it counted. */
export function alertMeta(alert: AlertView): string {
  const last = latestUpdate(alert);
  const change = last.change === "opened" ? "opened" : "updated";
  const days = span(last.rationale.window_from, last.rationale.window_to);
  return (
    `${days.charAt(0).toUpperCase()}${days.slice(1)} · ${change} day ${last.day}, ` +
    `${formatTime(last.minute)} · ${count(last.counted.length, "transaction")}`
  );
}

/** The payments a day's alerts single out, each with the alerts that do. */
export type SingledOut = ReadonlyMap<TxnId, AlertView[]>;

/** What the client's alerts opened or updated on `day` single out, as the server lists it, in the
 * view's order. It's what turns red. */
export function singledOut(view: GameView, client: ClientId, day: number): SingledOut {
  const out = new Map<TxnId, AlertView[]>();
  for (const alert of view.alerts.filter((a) => a.client === client)) {
    const update = alert.updates.find((u) => u.day === day);
    for (const id of update?.singled_out ?? []) out.set(id, [...(out.get(id) ?? []), alert]);
  }
  return out;
}

/** The names of the rules that single out any of the payments, once each. */
export function ruleNames(singled: SingledOut, txns: TxnId[]): string[] {
  return [...new Set(txns.flatMap((id) => singled.get(id) ?? []).map((a) => ruleName(a.rule)))];
}

/** A whole percentage, as a rationale states it. */
function percent(share: number): string {
  return `${Math.round(share * 100)}%`;
}
