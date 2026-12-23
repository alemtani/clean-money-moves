// The per-client counterparty graph and its marks, built only from the view (DECISIONS.md:
// the browser displays; first appearances come from the server's facts).
import type { AccountId } from "../api/generated/AccountId";
import type { ClientView } from "../api/generated/ClientView";
import type { Currency } from "../api/generated/Currency";
import type { GameView } from "../api/generated/GameView";
import type { TxnView } from "../api/generated/TxnView";
import {
  accountName,
  formatAmount,
  formatPayment,
  formatTime,
  fxTag,
  homeEquivalent,
  withTag,
} from "../format";
import type { Detail } from "../graph/GraphCard";
import {
  type EdgeTone,
  edgeWidth,
  type GraphEdge,
  type GraphInput,
  type GraphNode,
} from "../graph/layout";
import { ruleNames, singledOut } from "./alerts";
import { clientTransactions } from "./clients";

export type CounterpartyMark = "new" | "active" | "muted";
export type ClientGraphModel = { input: GraphInput; details: Map<string, Detail> };

/** One payment as the client sees it: which of its accounts, the other side, which way. */
type Payment = { txn: TxnView; own: AccountId; other: AccountId; into: boolean };

/** The client's payments through `day` with someone else. A transfer between its own accounts
 * is neither in nor out, so it's left out. */
function payments(view: GameView, client: ClientView, day: number): Payment[] {
  const mine = new Set(client.accounts.map((a) => a.id));
  return clientTransactions(view, client)
    .filter((t) => t.day <= day && !(mine.has(t.from) && mine.has(t.to)))
    .map((txn) => {
      const into = mine.has(txn.to);
      return { txn, into, own: into ? txn.to : txn.from, other: into ? txn.from : txn.to };
    });
}

/** Each of the client's counterparties through `day`, in order of first appearance: "new" on
 * its first day, "active" on a later day with a payment that day, else "muted". */
export function counterpartyMarks(
  view: GameView,
  client: ClientView,
  day: number,
): Map<AccountId, CounterpartyMark> {
  const today = new Set(
    payments(view, client, day)
      .filter((p) => p.txn.day === day)
      .map((p) => p.other),
  );
  const marks = new Map<AccountId, CounterpartyMark>();
  for (const seen of view.facts.first_seen) {
    if (seen.client !== client.id || seen.day > day) continue;
    const mark = seen.day === day ? "new" : today.has(seen.counterparty) ? "active" : "muted";
    marks.set(seen.counterparty, mark);
  }
  return marks;
}

/** The client's counterparty graph through `day`: senders left, its accounts in a box in the
 * middle, recipients right, counterparties both ways underneath. One edge per counterparty,
 * account and direction. Every edge has details for the card under the graph. */
export function clientGraph(view: GameView, client: ClientView, day: number): ClientGraphModel {
  const marks = counterpartyMarks(view, client, day);
  const all = payments(view, client, day);
  const ways = new Map<AccountId, Set<boolean>>();
  for (const p of all) ways.set(p.other, (ways.get(p.other) ?? new Set()).add(p.into));
  // Senders only pay in, recipients are only paid; "both" is everyone who does both.
  const side = (into: boolean | "both") =>
    [...marks.keys()]
      .filter((id) => {
        const w = ways.get(id);
        return into === "both" ? w?.size === 2 : w?.size === 1 && w.has(into);
      })
      .map((id) => counterpartyNode(view, id, marks.get(id)));
  const accounts: GraphNode[] = client.accounts.map((a) => ({
    id: a.id,
    name: `···${a.number.slice(-4)}`,
    sub: a.bank_name,
    tone: "client",
  }));
  const below = side("both");
  const belowIds = new Set(below.map((n) => n.id));
  const groups = groupBy(all, (p) => (p.into ? `${p.other}>${p.own}` : `${p.own}>${p.other}`));
  const singled = singledOut(view, client.id, day);
  const rules = new Map(
    groups.map(([id, group]) => [
      id,
      ruleNames(
        singled,
        group.map((p) => p.txn.id),
      ),
    ]),
  );
  const edges = groups.map(([id, group]) =>
    moneyEdge(id, group, marks, belowIds, view.case.home_currency, rules.get(id)!.length > 0),
  );
  const input = {
    columns: [side(true), accounts, side(false)],
    below,
    edges,
    group: { label: client.name, ids: client.accounts.map((a) => a.id) },
  };
  return { input, details: details(view, client, input, marks, rules) };
}

function counterpartyNode(
  view: GameView,
  id: AccountId,
  mark: CounterpartyMark | undefined,
): GraphNode {
  const node: GraphNode = {
    id,
    name: accountName(view, id),
    sub: `@ ${account(view, id).bank}`,
    tone: mark === "muted" ? "muted" : "normal",
  };
  return mark === "new" ? { ...node, badge: { text: "NEW", tone: "accent" } } : node;
}

/** One edge for a counterparty's payments to or from one account, labelled with the amount,
 * format, day and time of one payment, or the count, total, formats and days of repeats, drawn
 * without the formats, which can run wider than the gap. The amount is tagged FX when foreign,
 * with its home-currency equivalent. It's red when `alerted`, and muted, as any
 * edge, when the counterparty is quiet today. */
function moneyEdge(
  id: string,
  group: Payment[],
  marks: Map<AccountId, CounterpartyMark>,
  below: Set<AccountId>,
  home: Currency,
  alerted: boolean,
): GraphEdge {
  const first = group[0]!;
  const amounts = group.map(amountOf);
  const inHome = amounts.reduce((sum, a) => sum + a.home, 0);
  const shown = total(amounts, inHome, home);
  const amount = withTag(
    formatAmount(shown.value, shown.currency),
    fxTag(
      home,
      amounts.map((a) => a.currency),
    ),
  );
  const equivalent = homeEquivalent(inHome, shown.currency, home);
  const days = dayRange(group);
  const repeat = (line: string) => [`${group.length}× · ${amount}`, after(line, equivalent)];
  const label =
    group.length === 1
      ? [`${amount} · ${formatPayment(first.txn.format)}`, after(when(first.txn), equivalent)]
      : repeat(`${formats(group)} · ${days}`);
  return {
    id,
    from: first.into ? first.other : first.own,
    to: first.into ? first.own : first.other,
    label,
    ...(group.length > 1 && { short: repeat(days) }),
    width: edgeWidth(inHome, home),
    tone: tone(alerted, marks.get(first.other) === "muted"),
    labelAt: below.has(first.other) ? 0.5 : first.into ? 0.3 : 0.7,
  };
}

/** An edge's tone: red when today's alerts single it out, faded when quiet today, or both. */
function tone(alerted: boolean, quiet: boolean): EdgeTone {
  if (alerted) return quiet ? "alerted-muted" : "alerted";
  return quiet ? "muted" : "normal";
}

/** What moved on the client's side: received when paid in, paid when paid out. */
function amountOf(p: Payment): { value: number; currency: Currency; home: number } {
  return p.into
    ? { value: p.txn.amount_received, currency: p.txn.currency_received, home: p.txn.home_received }
    : { value: p.txn.amount_paid, currency: p.txn.currency_paid, home: p.txn.home_paid };
}

/** The total in the payments' currency, or in the home one when they differ. */
function total(
  amounts: { value: number; currency: Currency }[],
  inHome: number,
  home: Currency,
): { value: number; currency: Currency } {
  const currency = amounts[0]!.currency;
  return amounts.every((a) => a.currency === currency)
    ? { value: amounts.reduce((sum, a) => sum + a.value, 0), currency }
    : { value: inHome, currency: home };
}

function when(t: TxnView): string {
  return `d${t.day} ${formatTime(t.minute)}`;
}

/** A label line, with the home-currency equivalent after it if there is one. */
function after(line: string, equivalent: string | null): string {
  return equivalent === null ? line : `${line} · ${equivalent}`;
}

function formats(group: Payment[]): string {
  return [...new Set(group.map((p) => formatPayment(p.txn.format)))].join(" / ");
}

function dayRange(group: Payment[]): string {
  const firstDay = group[0]!.txn.day;
  const lastDay = group[group.length - 1]!.txn.day;
  return firstDay === lastDay ? `d${firstDay}` : `d${firstDay}–${lastDay}`;
}

/** Each edge's label, its counterparty's bank, the day that counterparty was first seen, and the
 * rules singling the edge out today. */
function details(
  view: GameView,
  client: ClientView,
  input: GraphInput,
  marks: Map<AccountId, CounterpartyMark>,
  rules: Map<string, string[]>,
): Map<string, Detail> {
  const out = new Map<string, Detail>();
  const nodes = [...input.columns.flat(), ...(input.below ?? [])];
  const name = new Map(nodes.map((n) => [n.id, n.name]));
  const firstDay = new Map(
    view.facts.first_seen.filter((f) => f.client === client.id).map((f) => [f.counterparty, f.day]),
  );
  for (const e of input.edges) {
    const other = marks.has(e.from) ? e.from : e.to;
    const seen =
      marks.get(other) === "new" ? "First seen today" : `First seen day ${firstDay.get(other)}`;
    const names = rules.get(e.id)!;
    const alerted = names.length > 0 ? [`Alert: ${names.join(", ")}`] : [];
    const lines = [...e.label, `@ ${account(view, other).bank}`, seen, ...alerted];
    const title = `${name.get(e.from)} → ${name.get(e.to)}`;
    out.set(e.id, { heading: "Selected edge", title, lines });
  }
  return out;
}

/** An account's bank and number, a client's or a counterparty's. */
export function account(view: GameView, id: AccountId): { bank: string; number: string } {
  const own = view.clients.flatMap((c) => c.accounts).find((a) => a.id === id);
  if (own) return { bank: own.bank_name, number: own.number };
  const other = view.counterparties.find((c) => c.account === id);
  return { bank: other?.bank_name ?? "", number: other?.number ?? "" };
}

function groupBy<T>(items: T[], key: (item: T) => string): [string, T[]][] {
  const groups = new Map<string, T[]>();
  for (const item of items) groups.set(key(item), [...(groups.get(key(item)) ?? []), item]);
  return [...groups];
}
