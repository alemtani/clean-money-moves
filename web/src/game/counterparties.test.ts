import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import type { ClientView } from "../api/generated/ClientView";
import type { GameView } from "../api/generated/GameView";
import type { TxnView } from "../api/generated/TxnView";
import { edgeWidth } from "../graph/layout";
import { clientGraph, counterpartyMarks } from "./counterparties";

// Expected values are worked out by hand from fixtures/scenarios/fixture/v1.json and its
// EXPECTED.md. The view below is the fixture through day 3, as the server sends it.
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

// EXPECTED.md, "First appearance of each counterparty, per client", through day 3.
const FIRST_SEEN: [string, string, number][] = [
  ["A", "acc_x_flour", 1],
  ["A", "acc_x_cards", 1],
  ["A", "acc_b1", 3],
  ["C", "acc_x_b1", 2],
  ["C", "acc_x_b2", 2],
  ["C", "acc_x_b3", 2],
  ["C", "acc_x_b4", 2],
  ["D", "acc_x_tours", 1],
  ["D", "acc_x_holcards", 1],
  ["D", "acc_x_school", 3],
  ["E", "acc_x_booking", 1],
  ["E", "acc_x_s1", 1],
  ["E", "acc_x_s2", 2],
  ["E", "acc_x_s3", 2],
  ["E", "acc_x_r1", 3],
];

// EXPECTED.md, "Alerts": through day 3, rapid movement's al_9 holds these of D's (the
// fixture's other alerts are left out).
const AL_9_DAY_3 = ["t17", "t20", "t38", "t39", "t27"];

const clients = fixture.clients.map((c) => ({
  id: c.id,
  name: c.name,
  accounts: fixture.accounts
    .filter((a) => a.holder.client === c.id)
    .map((a) => ({ id: a.id, number: a.number, bank_name: bank(a.bank) })),
})) as unknown as ClientView[];
const client = (id: string) => clients.find((c) => c.id === id)!;

/** The view with this client in front. */
const view = (id: string) =>
  ({
    case: fixture.case,
    client: client(id),
    // Every other account, another client's under that client's name.
    counterparties: fixture.accounts
      .filter((a) => a.holder.client !== id)
      .map((a) => ({
        account: a.id,
        name: a.holder.name ?? client(a.holder.client!).name,
        number: a.number,
        bank_name: bank(a.bank),
      })),
    transactions: fixture.transactions
      .filter((t) => t.day <= 3)
      .map((t) => ({
        ...t,
        home_paid: t.amount_paid * rate(t.currency_paid),
        home_received: t.amount_received * rate(t.currency_received),
        alerts: AL_9_DAY_3.includes(t.id) ? ["al_9"] : [],
      })),
    // EXPECTED.md, "Singled out": al_8's and al_9's day 3.
    alerts: [
      {
        client: "D",
        rule: "rapid_movement",
        updates: [{ day: 3, singled_out: [] }],
      },
      {
        client: "D",
        rule: "round_amounts",
        updates: [{ day: 3, singled_out: ["t02", "t09", "t20", "t38", "t39"] }],
      },
    ],
    facts: {
      first_seen: FIRST_SEEN.map(([client, counterparty, day]) => ({ client, counterparty, day })),
    },
  }) as unknown as GameView;
const marks = (id: string, day: number) =>
  Object.fromEntries(counterpartyMarks(view(id), client(id), day));

describe("counterpartyMarks", () => {
  it("marks a counterparty new on its first day, active on a later day with a payment, else muted", () => {
    expect(marks("E", 2)).toEqual({
      acc_x_booking: "active", // t14
      acc_x_s1: "muted", // t05 on day 1 only
      acc_x_s2: "new", // t15
      acc_x_s3: "new", // t16
    });
    expect(marks("E", 3)).toEqual({
      acc_x_booking: "active", // t25
      acc_x_s1: "muted",
      acc_x_s2: "muted",
      acc_x_s3: "muted",
      acc_x_r1: "new", // t22
    });
  });

  it("gives day 1 no special treatment: everything there is new", () => {
    expect(marks("E", 1)).toEqual({ acc_x_booking: "new", acc_x_s1: "new" });
    expect(marks("C", 1)).toEqual({});
  });

  it("counts another client as a counterparty, and an internal transfer as none", () => {
    expect(marks("A", 3)).toEqual({ acc_x_flour: "active", acc_x_cards: "active", acc_b1: "new" });
    // t26 moves money between C's own accounts on day 3: the senders from day 2 stay muted.
    expect(marks("C", 3)).toEqual({
      acc_x_b1: "muted",
      acc_x_b2: "muted",
      acc_x_b3: "muted",
      acc_x_b4: "muted",
    });
  });
});

describe("clientGraph", () => {
  const e3 = clientGraph(view("E"), client("E"), 3);
  const ids = (nodes: { id: string }[] | undefined) => nodes?.map((n) => n.id);

  it("puts senders left, the client's accounts in its box in the middle, recipients right", () => {
    expect(e3.input.columns.map(ids)).toEqual([
      ["acc_x_booking", "acc_x_s1", "acc_x_s2", "acc_x_s3"],
      ["acc_e1"],
      ["acc_x_r1"],
    ]);
    expect(e3.input.below).toEqual([]);
    expect(e3.input.group).toEqual({ label: "Fixture School of Motoring", ids: ["acc_e1"] });
  });

  it("names each box, with its bank, its mark and the client's account number", () => {
    const [senders, middle, recipients] = e3.input.columns;
    expect(senders?.[0]).toEqual({
      id: "acc_x_booking",
      name: "LessonBook Test Ltd",
      sub: "@ Northgate Test Bank",
      tone: "normal",
    });
    expect(senders?.[1]).toMatchObject({ name: "A. Pennyworth", tone: "muted" });
    expect(middle?.[0]).toEqual({
      id: "acc_e1",
      name: "···0006",
      sub: "Fixture Bank",
      tone: "client",
    });
    expect(recipients?.[0]).toEqual({
      id: "acc_x_r1",
      name: "Rhein Fahrzeuge Test GmbH",
      sub: "@ Rhine Test Bank",
      tone: "normal",
      badge: { text: "NEW", tone: "accent" },
    });
  });

  it("labels one payment with its amount, format, day and time, and repeats with count, total and days, drawn without their formats", () => {
    const edge = (id: string) => e3.input.edges.find((e) => e.id === id);
    // t04, t14, t25: £50 card each, days 1 to 3.
    expect(edge("acc_x_booking>acc_e1")).toEqual({
      id: "acc_x_booking>acc_e1",
      from: "acc_x_booking",
      to: "acc_e1",
      label: ["3× · £150.00", "Credit card · d1–3"],
      short: ["3× · £150.00", "d1–3"],
      width: edgeWidth(150, "GBP"),
      tone: "normal",
      labelAt: 0.3,
    });
    expect(edge("acc_x_s1>acc_e1")).toMatchObject({
      label: ["£900.00 · ACH", "d1 14:00"],
      tone: "muted",
    });
    // t22: €2,000 out at 09:05, £1,760.
    expect(edge("acc_e1>acc_x_r1")).toEqual({
      id: "acc_e1>acc_x_r1",
      from: "acc_e1",
      to: "acc_x_r1",
      label: ["€2,000.00 FX · ACH", "d3 09:05 · ≈ £1,760.00"],
      width: edgeWidth(1760, "GBP"),
      tone: "normal",
      labelAt: 0.7,
    });
  });

  it("draws no transfer between a client's own accounts", () => {
    // t21 (E to E): five edges, one per counterparty.
    expect(e3.input.edges).toHaveLength(5);
    // t26 (C's club to its ground fund): both accounts drawn, only the four senders' edges.
    const c3 = clientGraph(view("C"), client("C"), 3);
    expect(c3.input.columns.map(ids)).toEqual([
      ["acc_x_b1", "acc_x_b2", "acc_x_b3", "acc_x_b4"],
      ["acc_c1", "acc_c2"],
      [],
    ]);
    expect(c3.input.edges.map((e) => e.id)).toEqual([
      "acc_x_b1>acc_c1",
      "acc_x_b2>acc_c1",
      "acc_x_b3>acc_c1",
      "acc_x_b4>acc_c1",
    ]);
  });

  it("draws the graph through day N only", () => {
    const e2 = clientGraph(view("E"), client("E"), 2);
    expect(e2.input.columns.map(ids)).toEqual([
      ["acc_x_booking", "acc_x_s1", "acc_x_s2", "acc_x_s3"],
      ["acc_e1"],
      [],
    ]);
    expect(e2.input.edges.find((e) => e.id === "acc_x_booking>acc_e1")?.label).toEqual([
      "2× · £100.00",
      "Credit card · d1–2",
    ]);
  });

  it("tags repeats in a foreign currency and gives their value in pounds", () => {
    // t02, t09, t20: D pays Outback Tours A$1,000 by wire, days 1 to 3, £560 each; t39 the
    // school trip's A$12,000, £6,720, on day 3.
    const d3 = clientGraph(view("D"), client("D"), 3);
    expect(d3.input.edges.find((e) => e.id === "acc_d1>acc_x_tours")?.label).toEqual([
      "4× · A$15,000.00 FX",
      "Wire · d1–3 · ≈ £8,400.00",
    ]);
  });

  it("gives every edge details for the card, with when its counterparty was first seen", () => {
    expect(e3.details.get("acc_e1>acc_x_r1")).toEqual({
      heading: "Selected edge",
      title: "···0006 → Rhein Fahrzeuge Test GmbH",
      lines: [
        "€2,000.00 FX · ACH",
        "d3 09:05 · ≈ £1,760.00",
        "@ Rhine Test Bank",
        "First seen today",
      ],
    });
    // t05: Pennyworth's one payment, on day 1 (EXPECTED.md, first appearances).
    expect(e3.details.get("acc_x_s1>acc_e1")).toEqual({
      heading: "Selected edge",
      title: "A. Pennyworth → ···0006",
      lines: ["£900.00 · ACH", "d1 14:00", "@ Kestrel Test Bank", "First seen day 1"],
    });
    expect(e3.details.get("acc_x_s2>acc_e1")?.lines.at(-1)).toBe("First seen day 2");
    // Another client as a counterparty: t24, Robin Testwell (client B) pays A £20 on day 3.
    const a3 = clientGraph(view("A"), client("A"), 3);
    expect(a3.details.get("acc_b1>acc_a1")?.title).toBe("Robin Testwell → ···0001");
  });

  it("marks an edge red when today's alerts single out one of its payments, and names the rule", () => {
    // On day 3 D's round amounts alert singles out t02, t09, t20 and t39 to the tours and t38 from
    // the school. Rapid movement holds the card company's t17 and t27 too, but singles out none.
    const d3 = clientGraph(view("D"), client("D"), 3);
    expect(d3.input.edges.map((e) => [e.id, e.tone])).toEqual([
      ["acc_d1>acc_x_tours", "alerted"],
      ["acc_x_holcards>acc_d1", "normal"],
      ["acc_x_school>acc_d1", "alerted"],
    ]);
    expect(d3.details.get("acc_x_school>acc_d1")?.lines.at(-1)).toBe("Alert: Round amounts");
    expect(d3.details.get("acc_x_holcards>acc_d1")?.lines.at(-1)).toBe("First seen day 1");
    const e3edges = clientGraph(view("E"), client("E"), 3).input.edges;
    expect(e3edges.filter((e) => e.tone === "alerted")).toEqual([]);
  });

  it("leaves an edge plain on a day whose alerts single out none of its payments", () => {
    // As if day 4 brought D nothing: day 3's alert is no longer today's.
    const quiet = clientGraph(view("D"), client("D"), 4);
    expect(quiet.input.edges.map((e) => e.tone)).toEqual(["muted", "muted", "muted"]);
  });

  it("gives the boxes no details: only edges are selectable", () => {
    expect([...e3.details.keys()]).toEqual(e3.input.edges.map((e) => e.id));
  });
});

describe("clientGraph, both ways", () => {
  // Not in the fixture: one account that pays the client on day 1 and is paid on day 2.
  const txn = (id: string, day: number, from: string, to: string, amount: number) => ({
    id,
    day,
    minute: 600,
    from,
    to,
    amount_paid: amount,
    currency_paid: "USD",
    amount_received: amount,
    currency_received: "USD",
    home_paid: amount * 0.8,
    home_received: amount * 0.8,
    format: "wire",
    reference: "",
    alerts: [],
  });
  const x: ClientView = {
    id: "X",
    name: "Both Ways Ltd",
    kind: "business",
    category: null,
    description: "",
    expected: { daily_in: 0, daily_out: 0, formats: ["wire"], counterparties: "", source_of_funds: "" },
    accounts: [{ id: "acc_x", number: "0000 1234", bank_name: "Fixture Bank" }],
  };
  const both = {
    case: { home_currency: "GBP" },
    client: x,
    counterparties: [{ account: "acc_p", name: "P. Partner", number: "9", bank_name: "Other" }],
    transactions: [txn("u1", 1, "acc_p", "acc_x", 100), txn("u2", 2, "acc_x", "acc_p", 40)],
    alerts: [],
    facts: { first_seen: [{ client: "X", counterparty: "acc_p", day: 1 }] },
  } as unknown as GameView;

  it("totals repeats in different currencies in the home currency, tagged", () => {
    // u1 $100 (£80) and u3 £100 from P: £180 in all, with a currency foreign to GBP.
    const u3 = {
      ...txn("u3", 2, "acc_p", "acc_x", 100),
      currency_paid: "GBP",
      currency_received: "GBP",
      home_paid: 100,
      home_received: 100,
    };
    const mixed = { ...both, transactions: [txn("u1", 1, "acc_p", "acc_x", 100), u3] };
    expect(clientGraph(mixed as GameView, x, 2).input.edges[0]?.label).toEqual([
      "2× · £180.00 FX",
      "Wire · d1–2",
    ]);
  });

  it("mutes a red edge whose counterparty is quiet today", () => {
    // Round amounts opens on day 3 over days 1 to 3, singling out day 1's payment from P.
    const alerts = [
      { client: "X", rule: "round_amounts", updates: [{ day: 3, singled_out: ["u1"] }] },
    ];
    const g = clientGraph({ ...both, alerts } as unknown as GameView, x, 3);
    expect(g.input.edges.map((e) => [e.id, e.tone])).toEqual([
      ["acc_p>acc_x", "alerted-muted"],
      ["acc_x>acc_p", "muted"],
    ]);
  });

  it("puts a counterparty that both pays and is paid in the row underneath, an edge each way", () => {
    const g = clientGraph(both, x, 2);
    expect(g.input.columns.map((col) => col.length)).toEqual([0, 1, 0]);
    expect(g.input.below?.map((n) => n.id)).toEqual(["acc_p"]);
    expect(g.input.edges.map((e) => [e.id, e.label, e.labelAt])).toEqual([
      ["acc_p>acc_x", ["US$100.00 FX · Wire", "d1 10:00 · ≈ £80.00"], 0.5],
      ["acc_x>acc_p", ["US$40.00 FX · Wire", "d2 10:00 · ≈ £32.00"], 0.5],
    ]);
  });
});
