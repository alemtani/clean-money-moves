import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import type { DebriefView } from "../api/generated/DebriefView";
import type { FlowEdge } from "../api/generated/FlowEdge";
import type { FlowGraph } from "../api/generated/FlowGraph";
import type { GameView } from "../api/generated/GameView";
import type { TxnView } from "../api/generated/TxnView";
import { edgeWidth } from "../graph/layout";
import { debriefFlow, flowAt, hopColumns } from "./debriefFlow";

// Expected values are worked out by hand from fixtures/scenarios/fixture/v1.json and its
// EXPECTED.md. The launderer is E (Fixture School of Motoring, acc_e1). Its laundering hops, in
// time order: t05 s1 → E £900 (d1 14:00), the hidden hop u1 → s2 £1,250 (d1 23:00, at other
// banks), t15 s2 → E £1,200 (d2 15:30), t16 s3 → E £700 (d2 16:10), t22 E → r1 €2,000
// (d3 09:05), t30 E → r2 $1,500 (d4 00:40) and the cash-out t36 E → r3 £1,000 (d5 00:50). t21
// and t29 are conversions inside acc_e1, so the server leaves them out of the flow. USD rates:
// GBP 1.25, EUR 1.1.
type Fixture = {
  banks: { id: string; name: string }[];
  accounts: {
    id: string;
    bank: string;
    number: string;
    holder: { kind: string; client?: string; name?: string };
  }[];
  case: { home_currency: string };
  clients: { id: string; name: string }[];
  transactions: Omit<TxnView, "home_paid" | "home_received">[];
  usd_rates: Record<string, number>;
};
const fixture: Fixture = JSON.parse(
  readFileSync(new URL("../../../fixtures/scenarios/fixture/v1.json", import.meta.url), "utf8"),
);
const bank = (id: string) => fixture.banks.find((b) => b.id === id)?.name ?? id;
/** Pounds, the fixture's home currency, per unit. */
const rate = (currency: string) => (fixture.usd_rates[currency] ?? 1) / 1.25;
const mine = new Set(["acc_e1"]);

const hop = (
  from: string,
  to: string,
  day: number,
  minute: number,
  amount_home: number,
  visible = true,
): FlowEdge => ({ from, to, day, minute, amount_home, visible });

// The flow as the server sends it (crates/game/src/debrief.rs): nodes in order of first
// appearance, hops in time order.
const FLOW: FlowGraph = {
  nodes: [
    { account: "acc_x_s1", label: "A. Pennyworth", role: "counterparty" },
    { account: "acc_e1", label: "Fixture School of Motoring", role: "launderer" },
    { account: "acc_h_u1", label: "Upstream Holder [leak:hidden-account]", role: "hidden" },
    { account: "acc_x_s2", label: "B. Okonkwo-Hale", role: "counterparty" },
    { account: "acc_x_s3", label: "C. Marchetti", role: "counterparty" },
    { account: "acc_x_r1", label: "Rhein Fahrzeuge Test GmbH", role: "counterparty" },
    { account: "acc_x_r2", label: "Liberty Instructor Academy Test", role: "counterparty" },
    { account: "acc_x_r3", label: "Northern Car Exports Test", role: "counterparty" },
  ],
  edges: [
    hop("acc_x_s1", "acc_e1", 1, 840, 900),
    hop("acc_h_u1", "acc_x_s2", 1, 1380, 1250, false),
    hop("acc_x_s2", "acc_e1", 2, 930, 1200),
    hop("acc_x_s3", "acc_e1", 2, 970, 700),
    hop("acc_e1", "acc_x_r1", 3, 545, 1760),
    hop("acc_e1", "acc_x_r2", 4, 40, 1200),
    hop("acc_e1", "acc_x_r3", 5, 50, 1000),
  ],
};

const transactions: TxnView[] = fixture.transactions
  .filter((t) => mine.has(t.from) || mine.has(t.to))
  .map((t) => ({
    ...t,
    home_paid: t.amount_paid * rate(t.currency_paid),
    home_received: t.amount_received * rate(t.currency_received),
  }));

const debrief = {
  launderer: "E",
  cash_out: { day: 5, minute: 50, txn: "t36" },
  launderer_transactions: transactions,
  flow: FLOW,
} as unknown as DebriefView;

const view = {
  case: fixture.case,
  clients: fixture.clients.map((c) => ({
    id: c.id,
    name: c.name,
    accounts: fixture.accounts
      .filter((a) => a.holder.client === c.id)
      .map((a) => ({ id: a.id, number: a.number, bank_name: bank(a.bank) })),
  })),
  counterparties: fixture.accounts
    .filter((a) => a.holder.kind === "external" && a.id !== "acc_h_u1")
    .map((a) => ({
      account: a.id,
      name: a.holder.name,
      number: a.number,
      bank_name: bank(a.bank),
    })),
} as unknown as GameView;

const model = debriefFlow(view, debrief);
const edge = (step: number) => model.input.edges.find((e) => e.step === step);

describe("hopColumns", () => {
  it("puts each account at its hop distance from the launderer, in order of first appearance", () => {
    expect(hopColumns(FLOW)).toEqual({
      columns: [
        ["acc_h_u1"],
        ["acc_x_s1", "acc_x_s2", "acc_x_s3"],
        ["acc_e1"],
        ["acc_x_r1", "acc_x_r2", "acc_x_r3"],
      ],
      below: [],
    });
  });

  it("puts an account both upstream and downstream underneath, and further hops further out", () => {
    const flow: FlowGraph = {
      nodes: [
        { account: "x", label: "X", role: "counterparty" },
        { account: "L", label: "L", role: "launderer" },
        { account: "r", label: "R", role: "counterparty" },
        { account: "r2", label: "R2", role: "hidden" },
      ],
      edges: [
        hop("x", "L", 1, 0, 10),
        hop("L", "x", 1, 1, 10),
        hop("L", "r", 1, 2, 10),
        hop("r", "r2", 1, 3, 10, false),
      ],
    };
    expect(hopColumns(flow)).toEqual({ columns: [["L"], ["r"], ["r2"]], below: ["x"] });
  });
});

describe("debriefFlow", () => {
  it("draws the launderer, the hidden account, the counterparties and the cash-out's recipient", () => {
    const [hidden, senders, middle, recipients] = model.input.columns;
    expect(hidden).toEqual([
      {
        id: "acc_h_u1",
        name: "Upstream Holder [leak:hidden-account]",
        sub: "other bank, not yours",
        tone: "hidden",
      },
    ]);
    expect(senders?.[0]).toEqual({
      id: "acc_x_s1",
      name: "A. Pennyworth",
      sub: "@ Kestrel Test Bank",
      tone: "normal",
    });
    expect(middle).toEqual([
      {
        id: "acc_e1",
        name: "Fixture School of Motoring",
        sub: "···0006 · your client",
        tone: "launderer",
        badge: { text: "LAUNDERER", tone: "red" },
      },
    ]);
    expect(recipients?.[1]).toEqual({
      id: "acc_x_r2",
      name: "Liberty Instructor Academy Test",
      sub: "@ Liberty Test Bank",
      tone: "normal",
    });
    expect(recipients?.[2]).toEqual({
      id: "acc_x_r3",
      name: "Northern Car Exports Test",
      sub: "@ Northgate Test Bank",
      tone: "normal",
      badge: { text: "CASH-OUT", tone: "amber" },
    });
    expect(model.input.below).toEqual([]);
  });

  it("numbers the hops in time order: laundering solid, hidden dashed, the cash-out marked", () => {
    expect(model.input.edges.map((e) => [e.step, e.from, e.to, e.tone])).toEqual([
      [1, "acc_x_s1", "acc_e1", "laundering"],
      [2, "acc_h_u1", "acc_x_s2", "hidden"],
      [3, "acc_x_s2", "acc_e1", "laundering"],
      [4, "acc_x_s3", "acc_e1", "laundering"],
      [5, "acc_e1", "acc_x_r1", "laundering"],
      [6, "acc_e1", "acc_x_r2", "laundering"],
      [7, "acc_e1", "acc_x_r3", "cashout"],
    ]);
    expect(model.span).toBe("d1 → d5");
  });

  it("labels a seen hop from its transaction, and a hidden hop in the home currency", () => {
    expect(edge(1)).toEqual({
      id: "hop-1",
      from: "acc_x_s1",
      to: "acc_e1",
      label: ["£900.00 · ACH", "d1 14:00"],
      width: edgeWidth(900, "GBP"),
      tone: "laundering",
      labelAt: 0.3, // towards the launderer: near its sender, clear of the others
      step: 1,
    });
    expect(edge(2)?.label).toEqual(["hidden hop", "d1 23:00 · £1,250.00"]);
    // Foreign to the case's GBP: tagged. Away from the launderer: near its recipient.
    expect(edge(5)).toMatchObject({
      label: ["€2,000.00 FX · ACH", "d3 09:05 · ≈ £1,760.00"],
      labelAt: 0.7,
    });
    // Only an amount in foreign currency has its value in pounds.
    expect(edge(6)?.label).toEqual(["US$1,500.00 FX · ACH", "d4 00:40 · ≈ £1,200.00"]);
    expect(edge(7)?.label).toEqual(["£1,000.00 · ACH", "d5 00:50"]);
  });

  it("sorts hops by day and minute, and labels a hop with no matching transaction in the home currency", () => {
    const [first, ...rest] = FLOW.edges;
    const odd = { ...first!, minute: 841 };
    const m = debriefFlow(view, {
      ...debrief,
      flow: { ...FLOW, edges: [...rest, odd] },
    });
    expect(m.input.edges[0]).toMatchObject({
      step: 1,
      label: ["£900.00", "d1 14:01"],
    });
    expect(m.input.edges[6]).toMatchObject({ step: 7, tone: "cashout" });
  });

  it("spreads repeated hops between two accounts and draws only their step numbers", () => {
    const again = hop("acc_x_s3", "acc_e1", 3, 0, 700);
    const m = debriefFlow(view, { ...debrief, flow: { ...FLOW, edges: [...FLOW.edges, again] } });
    const s3 = m.input.edges.filter((e) => e.from === "acc_x_s3");
    expect(s3.map((e) => e.labelAt)).toEqual([0.2, 0.8]);
    // Their text stays in the card: t16 Marchetti → E £700 (d2 16:10), then the copy.
    expect(s3.map((e) => e.short)).toEqual([[], []]);
    expect(s3.map((e) => e.label)).toEqual([
      ["£700.00 · ACH", "d2 16:10"],
      ["£700.00", "d3 00:00"],
    ]);
    expect(m.input.edges.find((e) => e.from === "acc_x_s1")?.short).toBeUndefined();
  });

  it("gives every hop details for the card, and the boxes none", () => {
    expect(model.details.get("hop-2")).toEqual({
      heading: "Hop 2 of 7",
      title: "Upstream Holder [leak:hidden-account] → B. Okonkwo-Hale",
      lines: ["hidden hop", "d1 23:00 · £1,250.00", "Between other banks: hidden from you"],
    });
    expect(model.details.get("hop-7")).toEqual({
      heading: "Hop 7 of 7",
      title: "Fixture School of Motoring → Northern Car Exports Test",
      lines: ["£1,000.00 · ACH", "d5 00:50", "The cash-out: the last payment"],
    });
    expect(model.details.get("hop-1")?.lines).toEqual(["£900.00 · ACH", "d1 14:00"]);
    // Only hops are selectable: the boxes have no details.
    const hops = ["hop-1", "hop-2", "hop-3", "hop-4", "hop-5", "hop-6", "hop-7"];
    expect([...model.details.keys()]).toEqual(hops);
  });
});

describe("flowAt", () => {
  it("shows every hop at step 0", () => {
    expect(flowAt(model, 0)).toEqual({
      input: model.input,
      selected: null,
      status: "all 7 hops · d1 → d5",
    });
  });

  it("shows the hops through step k, with hop k selected", () => {
    const at = flowAt(model, 2);
    expect(at.input.edges.map((e) => e.step)).toEqual([1, 2]);
    expect(at.input.columns).toEqual(model.input.columns);
    expect(at.selected).toBe("hop-2");
    expect(at.status).toBe("hop 2 of 7 · d1 23:00");
    expect(flowAt(model, 7).input.edges).toHaveLength(7);
  });
});
