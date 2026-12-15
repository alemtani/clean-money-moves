// The debrief's flow graph (PRD §3.6), built only from what the debrief sends: the server
// decides which hops were laundering and which were hidden; this lays them out and labels them.
import type { AccountId } from "../api/generated/AccountId";
import type { Currency } from "../api/generated/Currency";
import type { DebriefView } from "../api/generated/DebriefView";
import type { FlowEdge } from "../api/generated/FlowEdge";
import type { FlowGraph } from "../api/generated/FlowGraph";
import type { FlowNode } from "../api/generated/FlowNode";
import type { GameView } from "../api/generated/GameView";
import type { TxnView } from "../api/generated/TxnView";
import { formatAmount, formatPayment, formatTime } from "../format";
import type { Detail } from "../graph/GraphCard";
import type { GraphSelection } from "../graph/LayeredGraph";
import { edgeWidth, type GraphEdge, type GraphInput, type GraphNode } from "../graph/layout";

export type FlowModel = {
  input: GraphInput;
  details: Map<string, Detail>;
  /** Edge ids in time order, hop k at k - 1, with its day and time. */
  hops: { id: string; when: string }[];
  /** The days the hops span, "d1 → d4". */
  span: string;
};

/** Columns by hop distance from the launderer's accounts: k hops upstream, k columns left of
 * them; k hops downstream, k columns right. Each column in order of first appearance. An account
 * both upstream and downstream (a cycle), or neither, goes in the row underneath. */
export function hopColumns(flow: FlowGraph): { columns: AccountId[][]; below: AccountId[] } {
  const centre = flow.nodes.filter((n) => n.role === "launderer").map((n) => n.account);
  const up = distances(
    centre,
    flow.edges.map((e) => [e.to, e.from]),
  );
  const down = distances(
    centre,
    flow.edges.map((e) => [e.from, e.to]),
  );
  const place = new Map<AccountId, number>();
  const below: AccountId[] = [];
  for (const { account } of flow.nodes) {
    const [u, d] = [up.get(account), down.get(account)];
    if (u === 0 || d === 0) place.set(account, 0);
    else if (u !== undefined && d === undefined) place.set(account, -u);
    else if (d !== undefined && u === undefined) place.set(account, d);
    else below.push(account);
  }
  const lo = Math.min(0, ...place.values());
  const hi = Math.max(0, ...place.values());
  const columns = Array.from({ length: hi - lo + 1 }, (_, i) =>
    [...place].filter(([, at]) => at === lo + i).map(([account]) => account),
  );
  return { columns, below };
}

/** Hops from the start accounts along the links, breadth first. */
function distances(start: AccountId[], links: [AccountId, AccountId][]): Map<AccountId, number> {
  const out = new Map(start.map((a) => [a, 0]));
  const queue = [...start];
  for (let a = queue.shift(); a !== undefined; a = queue.shift()) {
    for (const [from, to] of links) {
      if (from !== a || out.has(to)) continue;
      out.set(to, out.get(a)! + 1);
      queue.push(to);
    }
  }
  return out;
}

/** The debrief's flow graph: every hop numbered in time order, laundering hops solid, hidden
 * ones dashed, the cash-out marked; every box and hop with details for the card. */
export function debriefFlow(view: GameView, debrief: DebriefView): FlowModel {
  const flow = debrief.flow;
  const hops = [...flow.edges].sort((a, b) => a.day - b.day || a.minute - b.minute);
  const txns = hops.map((h) => txnOf(h, debrief.launderer_transactions));
  const cashOut = txns.findIndex((t) => t?.id === debrief.cash_out.txn);
  const { columns, below } = hopColumns(flow);
  const centre = columns.findIndex((col) =>
    col.some((a) => flow.nodes.find((n) => n.account === a)?.role === "launderer"),
  );
  const inward = new Set(columns.slice(0, centre + 1).flat());
  const labelAt = spread(hops, (h) =>
    below.includes(h.from) || below.includes(h.to) ? 0.5 : inward.has(h.to) ? 0.3 : 0.7,
  );
  const edges: GraphEdge[] = hops.map((h, i) => ({
    id: `hop-${i + 1}`,
    from: h.from,
    to: h.to,
    label: hopLabel(h, txns[i], view.case.home_currency),
    width: edgeWidth(h.amount_usd),
    tone: !h.visible ? "hidden" : i === cashOut ? "cashout" : "laundering",
    labelAt: labelAt[i],
    step: i + 1,
  }));
  const cashTo = hops[cashOut]?.to;
  const node = (a: AccountId) => flowNode(view, flow.nodes.find((n) => n.account === a)!, cashTo);
  const input = { columns: columns.map((col) => col.map(node)), below: below.map(node), edges };
  const when = (h: FlowEdge) => `d${h.day} ${formatTime(h.minute)}`;
  return {
    input,
    details: details(view, flow.nodes, edges),
    hops: hops.map((h, i) => ({ id: `hop-${i + 1}`, when: when(h) })),
    span: `d${hops[0]?.day} → d${hops[hops.length - 1]?.day}`,
  };
}

/** A seen hop's transaction: the launderer's transaction with the same ends, day and minute. */
function txnOf(h: FlowEdge, transactions: TxnView[]): TxnView | undefined {
  if (!h.visible) return undefined;
  return transactions.find(
    (t) => t.from === h.from && t.to === h.to && t.day === h.day && t.minute === h.minute,
  );
}

/** Each hop's label position: `at(hop)`, or spread from 0.3 to 0.7 for repeated hops between
 * the same two accounts. */
function spread(hops: FlowEdge[], at: (h: FlowEdge) => number): number[] {
  const pair = (h: FlowEdge) => `${h.from}>${h.to}`;
  const count = new Map<string, number>();
  for (const h of hops) count.set(pair(h), (count.get(pair(h)) ?? 0) + 1);
  const seen = new Map<string, number>();
  return hops.map((h) => {
    const [n, i] = [count.get(pair(h))!, seen.get(pair(h)) ?? 0];
    seen.set(pair(h), i + 1);
    return n === 1 ? at(h) : 0.3 + (0.4 * i) / (n - 1);
  });
}

/** Amount paid and format, then day and time (and USD for a foreign currency). A hidden hop, or
 * a seen one whose transaction isn't in the debrief, has only the server's USD amount. */
function hopLabel(h: FlowEdge, txn: TxnView | undefined, home: Currency): string[] {
  const when = `d${h.day} ${formatTime(h.minute)}`;
  const usd = formatAmount(h.amount_usd, "USD");
  if (!h.visible) return ["hidden hop", `${when} · ${usd}`];
  if (txn === undefined) return [usd, when];
  const foreign = txn.currency_paid !== "USD" && txn.currency_paid !== home;
  return [
    `${formatAmount(txn.amount_paid, txn.currency_paid)} · ${formatPayment(txn.format)}`,
    foreign ? `${when} · ${usd}` : when,
  ];
}

function flowNode(view: GameView, n: FlowNode, cashTo: AccountId | undefined): GraphNode {
  const base = { id: n.account, name: n.label };
  const node: GraphNode =
    n.role === "launderer"
      ? {
          ...base,
          sub: `···${account(view, n.account).number.slice(-4)} · your client`,
          tone: "launderer",
          badge: { text: "LAUNDERER", tone: "red" },
        }
      : n.role === "hidden"
        ? { ...base, sub: "other bank, not yours", tone: "hidden" }
        : { ...base, sub: `@ ${account(view, n.account).bank}`, tone: "normal" };
  return n.account === cashTo ? { ...node, badge: { text: "CASH-OUT", tone: "amber" } } : node;
}

function details(view: GameView, nodes: FlowNode[], edges: GraphEdge[]): Map<string, Detail> {
  const out = new Map<string, Detail>();
  const name = new Map(nodes.map((n) => [n.account, n.label]));
  for (const n of nodes) {
    const { bank, number } = account(view, n.account);
    const lines =
      n.role === "hidden"
        ? ["At another bank: hidden from you during play"]
        : [
            `${bank} · ${number}`,
            ...(n.role === "launderer" ? ["Your client: the launderer"] : []),
          ];
    out.set(n.account, { heading: "Selected account", title: n.label, lines });
  }
  for (const e of edges) {
    const note = {
      hidden: ["Between other banks: hidden from you"],
      cashout: ["The cash-out: the last payment"],
    };
    out.set(e.id, {
      heading: `Hop ${e.step} of ${edges.length}`,
      title: `${name.get(e.from)} → ${name.get(e.to)}`,
      lines: [...e.label, ...(e.tone === "hidden" || e.tone === "cashout" ? note[e.tone] : [])],
    });
  }
  return out;
}

/** An account's bank and number, a client's or a counterparty's. */
function account(view: GameView, id: AccountId): { bank: string; number: string } {
  const own = view.clients.flatMap((c) => c.accounts).find((a) => a.id === id);
  if (own) return { bank: own.bank_name, number: own.number };
  const other = view.counterparties.find((c) => c.account === id);
  return { bank: other?.bank_name ?? "", number: other?.number ?? "" };
}

/** The graph at step `at`: 0 shows every hop; k (1 to n) shows hops 1 to k, with hop k selected
 * so the card shows it. */
export function flowAt(
  model: FlowModel,
  at: number,
): { input: GraphInput; selected: GraphSelection; status: string } {
  const n = model.hops.length;
  const hop = model.hops[at - 1];
  if (hop === undefined)
    return { input: model.input, selected: null, status: `all ${n} hops · ${model.span}` };
  return {
    input: { ...model.input, edges: model.input.edges.filter((e) => (e.step ?? 0) <= at) },
    selected: { kind: "edge", id: hop.id },
    status: `hop ${at} of ${n} · ${hop.when}`,
  };
}
