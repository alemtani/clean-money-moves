import { describe, expect, it } from "vitest";
import {
  clip,
  type Curve,
  edgeWidth,
  type GraphEdge,
  type GraphInput,
  layoutGraph,
  type Metrics,
  placeLabels,
  pointAt,
} from "./layout";

// Round numbers so every expected value below is worked out by hand.
const m: Metrics = {
  nodeWidth: 100,
  nodeHeight: 40,
  rowGap: 10,
  columnGap: 60,
  belowGap: 50,
  pad: 8,
  labels: true,
};
const node = (id: string) => ({ id, name: id, tone: "normal" as const });
const edge = (from: string, to: string) => ({
  id: `${from}-${to}`,
  from,
  to,
  label: [],
  width: 1,
  tone: "normal" as const,
});
// Two senders, one account inside the client's box, three recipients, one both-ways underneath.
const input: GraphInput = {
  columns: [[node("s1"), node("s2")], [node("c1")], [node("r1"), node("r2"), node("r3")]],
  below: [node("b1")],
  edges: [edge("s1", "c1"), edge("c1", "r3"), edge("b1", "c1"), edge("c1", "b1")],
  group: { label: "Client", ids: ["c1"] },
};

describe("layoutGraph", () => {
  const layout = layoutGraph(input, m);
  const box = (id: string) => layout.nodes.get(id);

  it("keeps its natural size: fixed node widths and gaps, the row underneath below the columns", () => {
    // 8 + 3 × 100 + 2 × 60 + 8 wide; 8 + 140 (the tallest column) + 50 + 40 + 8 high.
    expect([layout.width, layout.height]).toEqual([436, 246]);
  });

  it("centres every column on one line, the client's box included", () => {
    // Centre line at 8 + 140 / 2 = 78. Senders: 90 high, from 33.
    expect(box("s1")).toEqual({ x: 8, y: 33, w: 100, h: 40 });
    expect(box("s2")).toEqual({ x: 8, y: 83, w: 100, h: 40 });
    // The box is 28 (title) + 40 + 10 = 78 high, from 39; the account sits under its title.
    expect(layout.group).toEqual({ x: 158, y: 39, w: 120, h: 78 });
    expect(box("c1")).toEqual({ x: 168, y: 67, w: 100, h: 40 });
    // Recipients: 140 high, from 8.
    expect([box("r1")?.y, box("r2")?.y, box("r3")?.y]).toEqual([8, 58, 108]);
    expect(box("r3")?.x).toBe(328);
  });

  it("puts the row underneath under the middle column", () => {
    expect(box("b1")).toEqual({ x: 168, y: 198, w: 100, h: 40 });
  });

  it("runs a column edge from one box's right side to the next box's left side", () => {
    expect(layout.edges.get("s1-c1")).toEqual([
      [108, 53],
      [138, 53],
      [138, 87],
      [168, 87],
    ]);
    expect(layout.edges.get("c1-r3")?.[0]).toEqual([268, 87]);
    expect(layout.edges.get("c1-r3")?.[3]).toEqual([328, 128]);
  });

  it("runs the row underneath straight up into the client's box and down out of it, side by side", () => {
    // Into the box left of the node's centre (218 − 25), out of it right (218 + 25); the box's
    // bottom is 39 + 78.
    const up = layout.edges.get("b1-c1");
    expect([up?.[0], up?.[3]]).toEqual([
      [193, 198],
      [193, 117],
    ]);
    const down = layout.edges.get("c1-b1");
    expect([down?.[0], down?.[3]]).toEqual([
      [243, 117],
      [243, 198],
    ]);
  });

  it("keeps an empty column's space so the middle stays in the middle", () => {
    const gap = layoutGraph({ columns: [[node("a")], [], [node("b")]], edges: [] }, m);
    expect(gap.nodes.get("b")?.x).toBe(328);
    expect([gap.width, gap.height]).toEqual([436, 56]);
  });
});

describe("pointAt", () => {
  it("walks a cubic from its start to its end", () => {
    const curve = layoutGraph(input, m).edges.get("s1-c1")!;
    expect(pointAt(curve, 0)).toEqual([108, 53]);
    expect(pointAt(curve, 1)).toEqual([168, 87]);
    // (108 + 3 × 138 + 3 × 138 + 168) / 8 and (53 + 3 × 53 + 3 × 87 + 87) / 8.
    expect(pointAt(curve, 0.5)).toEqual([138, 70]);
  });
});

describe("edgeWidth", () => {
  it("grows with log10 of the amount, from 1 at 1,000 of its smallest units and under", () => {
    expect(edgeWidth(5, "GBP")).toBe(1);
    expect(edgeWidth(10, "GBP")).toBe(1);
    expect(edgeWidth(100, "GBP")).toBeCloseTo(2.1);
    expect(edgeWidth(1000, "GBP")).toBeCloseTo(3.2);
    // Yen have no pence: ¥1,000 is as thin as £10.
    expect(edgeWidth(1000, "JPY")).toBe(1);
    expect(edgeWidth(100_000, "JPY")).toBeCloseTo(3.2);
  });
});

describe("clip", () => {
  it("cuts a name past its room with an ellipsis", () => {
    expect(clip("Cardpoint Settlements", 12)).toBe("Cardpoint S…");
    expect(clip("J. Pike", 12)).toBe("J. Pike");
    expect(clip("Twelve chars", 12)).toBe("Twelve chars");
  });
});

describe("placeLabels", () => {
  // A level edge from (0, 100) to (300, 100): its middle is (150, 100). "£1.00 · ACH" is 11
  // characters at 6.65px plus 12 of padding, 85.15 wide; one line is 21 high.
  const level: Curve = [
    [0, 100],
    [150, 100],
    [150, 100],
    [300, 100],
  ];
  const money = (id: string, width: number, more: Partial<GraphEdge> = {}): GraphEdge => ({
    id,
    from: "a",
    to: "b",
    label: ["£1.00 · ACH"],
    width,
    tone: "normal",
    ...more,
  });
  const on = (...ids: string[]) => new Map(ids.map((id) => [id, level]));

  it("centres a label on its point, between the edge's ends", () => {
    const plate = placeLabels([money("e1", 1)], on("e1"), true).get("e1");
    expect(plate).toEqual({
      x: expect.closeTo(107.425),
      y: 89.5,
      w: expect.closeTo(85.15),
      h: 21,
      lines: ["£1.00 · ACH"],
    });
  });

  it("leaves a label that would cover one already placed to the card, the busier edge first", () => {
    const plates = placeLabels([money("small", 1), money("big", 3)], on("small", "big"), true);
    expect([...plates.keys()]).toEqual(["big"]);
  });

  it("places active edges before muted ones, whatever their money", () => {
    const edges = [money("muted", 5, { tone: "muted" }), money("active", 1)];
    expect([...placeLabels(edges, on("muted", "active"), true).keys()]).toEqual(["active"]);
  });

  it("keeps a covered hop's step number, on its own 32 by 18 plate", () => {
    const edges = [money("h1", 3, { step: 1 }), money("h2", 1, { step: 2 })];
    const plates = placeLabels(edges, on("h1", "h2"), true);
    expect(plates.get("h1")?.lines).toEqual(["£1.00 · ACH"]);
    expect(plates.get("h2")).toEqual({ x: 134, y: 91, w: 32, h: 18, lines: [], step: 2 });
  });

  it("draws only step numbers without room for text", () => {
    const plates = placeLabels([money("e1", 1), money("h1", 1, { step: 1 })], on("e1", "h1"), false);
    expect([...plates.keys()]).toEqual(["h1"]);
    expect(plates.get("h1")?.lines).toEqual([]);
  });
});
