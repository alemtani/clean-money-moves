// Layout for a layered graph of boxes and money edges (DECISIONS.md: plain SVG, own layout).
import type { Currency } from "../api/generated/Currency";

export type NodeTone = "normal" | "muted" | "hidden" | "client" | "launderer";
export type EdgeTone =
  | "normal"
  | "muted"
  | "hidden"
  | "laundering"
  | "cashout"
  | "alerted"
  | "alerted-muted";
export type BadgeTone = "accent" | "red" | "amber";

export type GraphNode = {
  id: string;
  name: string;
  sub?: string;
  tone: NodeTone;
  badge?: { text: string; tone: BadgeTone };
};
export type GraphEdge = {
  id: string;
  from: string;
  to: string;
  label: string[];
  /** A shorter label to draw on the edge, where `label` (for the card) is too wide. */
  short?: string[];
  width: number;
  tone: EdgeTone;
  labelAt?: number;
  step?: number;
};
export type GraphGroup = { label: string; ids: string[] };
export type GraphInput = {
  columns: GraphNode[][];
  below?: GraphNode[];
  edges: GraphEdge[];
  group?: GraphGroup;
};
export type Metrics = {
  nodeWidth: number;
  nodeHeight: number;
  rowGap: number;
  columnGap: number;
  belowGap: number;
  pad: number;
  labels: boolean;
};
export type Point = [number, number];
export type Curve = [Point, Point, Point, Point];
export type Box = { x: number; y: number; w: number; h: number };
export type Layout = {
  width: number;
  height: number;
  nodes: Map<string, Box>;
  group?: Box;
  edges: Map<string, Curve>;
};

// The client's box: room for its title above its nodes, and a margin round them.
const GROUP_HEAD = 28;
const GROUP_PAD = 10;

/** Positions at the graph's natural size: fixed node sizes and gaps, columns left to right, each
 * centred on one line, and the row underneath under the middle column. It never squeezes to fit;
 * its panel scrolls instead. */
export function layoutGraph(input: GraphInput, m: Metrics): Layout {
  const { columns, group } = input;
  const below = input.below ?? [];
  const inGroup = new Set(group?.ids ?? []);
  const stack = (count: number) =>
    count === 0 ? 0 : count * m.nodeHeight + (count - 1) * m.rowGap;
  const extent = (col: GraphNode[]) =>
    stack(col.length) + (col.some((n) => inGroup.has(n.id)) ? GROUP_HEAD + GROUP_PAD : 0);
  const mainHeight = Math.max(0, ...columns.map(extent));
  const centre = m.pad + mainHeight / 2;
  const nodes = new Map<string, Box>();
  let groupBox: Box | undefined;
  columns.forEach((col, i) => {
    const x = m.pad + i * (m.nodeWidth + m.columnGap);
    let y = centre - extent(col) / 2;
    if (col.some((n) => inGroup.has(n.id))) {
      groupBox = { x: x - GROUP_PAD, y, w: m.nodeWidth + 2 * GROUP_PAD, h: extent(col) };
      y += GROUP_HEAD;
    }
    col.forEach((n, r) =>
      nodes.set(n.id, { x, y: y + r * (m.nodeHeight + m.rowGap), w: m.nodeWidth, h: m.nodeHeight }),
    );
  });
  const columnsWidth =
    2 * m.pad + columns.length * m.nodeWidth + (columns.length - 1) * m.columnGap;
  const rowWidth = below.length * m.nodeWidth + Math.max(0, below.length - 1) * m.rowGap;
  const middle =
    m.pad + Math.floor(columns.length / 2) * (m.nodeWidth + m.columnGap) + m.nodeWidth / 2;
  const rowX = Math.max(m.pad, middle - rowWidth / 2);
  const rowY = m.pad + mainHeight + m.belowGap;
  below.forEach((n, i) =>
    nodes.set(n.id, {
      x: rowX + i * (m.nodeWidth + m.rowGap),
      y: rowY,
      w: m.nodeWidth,
      h: m.nodeHeight,
    }),
  );
  const height = m.pad + mainHeight + (below.length > 0 ? m.belowGap + m.nodeHeight : 0) + m.pad;
  const width = Math.max(columnsWidth, rowX + rowWidth + m.pad);
  const belowIds = new Set(below.map((n) => n.id));
  const bottom = (id: string, box: Box) =>
    groupBox && inGroup.has(id) ? groupBox.y + groupBox.h : box.y + box.h;
  const edges = new Map<string, Curve>();
  for (const e of input.edges) {
    const from = nodes.get(e.from);
    const to = nodes.get(e.to);
    if (!from || !to) continue;
    if (belowIds.has(e.from)) {
      const x = from.x + from.w / 4;
      edges.set(e.id, vertical([x, from.y], [x, bottom(e.to, to)]));
    } else if (belowIds.has(e.to)) {
      const x = to.x + (3 * to.w) / 4;
      edges.set(e.id, vertical([x, bottom(e.from, from)], [x, to.y]));
    } else {
      edges.set(e.id, sideways(from, to));
    }
  }
  return { width, height, nodes, group: groupBox, edges };
}

/** From one box's side to the facing side of the other, level at both ends. */
function sideways(from: Box, to: Box): Curve {
  const right = from.x < to.x;
  const p0: Point = [right ? from.x + from.w : from.x, from.y + from.h / 2];
  const p3: Point = [right ? to.x : to.x + to.w, to.y + to.h / 2];
  const dx = (p3[0] - p0[0]) / 2;
  return [p0, [p0[0] + dx, p0[1]], [p3[0] - dx, p3[1]], p3];
}

function vertical(p0: Point, p3: Point): Curve {
  const dy = (p3[1] - p0[1]) / 3;
  return [p0, [p0[0], p0[1] + dy], [p3[0], p3[1] - dy], p3];
}

export function pointAt(c: Curve, t: number): Point {
  const k = [(1 - t) ** 3, 3 * (1 - t) ** 2 * t, 3 * (1 - t) * t * t, t ** 3];
  const sum = (i: 0 | 1) => c.reduce((acc, p, j) => acc + (k[j] ?? 0) * p[i], 0);
  return [sum(0), sum(1)];
}

/** Stroke width from an amount: 1 at 1,000 of its currency's smallest units (£10, ¥1,000) and
 * under, then 1.1 more per power of ten. */
export function edgeWidth(amount: number, currency: Currency): number {
  const { maximumFractionDigits } = new Intl.NumberFormat("en-GB", {
    style: "currency",
    currency,
  }).resolvedOptions();
  const thin = 1000 / 10 ** (maximumFractionDigits ?? 2);
  return 1 + 1.1 * Math.log10(Math.max(amount, thin) / thin);
}

export type Plate = { x: number; y: number; w: number; h: number; lines: string[]; step?: number };

/** Where each edge's label goes, busiest first; a label that would cover one already placed is
 * left to the card (a numbered hop keeps its step number). */
export function placeLabels(
  edges: GraphEdge[],
  curves: Map<string, Curve>,
  text: boolean,
): Map<string, Plate> {
  const order = [...edges].sort(
    (a, b) => Number(a.tone === "muted") - Number(b.tone === "muted") || b.width - a.width,
  );
  const placed = new Map<string, Plate>();
  for (const e of order) {
    const curve = curves.get(e.id);
    if (!curve) continue;
    const at = e.labelAt ?? 0.5;
    const full = plateOn(curve, at, text ? (e.short ?? e.label) : [], e.step);
    const clear = (p: Plate) => [...placed.values()].every((q) => !overlap(p, q));
    if (full && clear(full)) placed.set(e.id, full);
    else if (e.step !== undefined) placed.set(e.id, plateOn(curve, at, [], e.step)!);
  }
  return placed;
}

/** Character width of JetBrains Mono at 11px, as drawn in subtitles and edge labels. */
export const SMALL_CHAR = 6.65;

/** A label's plate at `labelAt` along its edge: kept between the edge's ends when it fits there,
 * clear of the boxes it joins. On an edge to or from the row underneath, which runs straight up or
 * down, it sits beside the line: left of one going up, right of one going down, so the two edges
 * of a counterparty both ways don't meet. */
function plateOn(curve: Curve, at: number, lines: string[], step?: number): Plate | null {
  if (lines.length === 0 && step === undefined) return null;
  const [x, y] = pointAt(curve, at);
  const room = step === undefined ? 0 : 20;
  const w = Math.max(0, ...lines.map((l) => l.length * SMALL_CHAR)) + 12 + room;
  const h = lines.length === 0 ? 18 : 15 * lines.length + 6;
  const [lo, hi] = [Math.min(curve[0][0], curve[3][0]), Math.max(curve[0][0], curve[3][0])];
  const upright = curve[0][0] === curve[3][0];
  const beside = curve[3][1] < curve[0][1] ? x - 6 - w : x + 6;
  const between = Math.min(Math.max(x - w / 2, lo + 4), hi - 4 - w);
  const left = upright ? beside : hi - lo >= w + 8 ? between : x - w / 2;
  return { x: left, y: y - h / 2, w, h, lines, ...(step !== undefined && { step }) };
}

function overlap(a: Plate, b: Plate): boolean {
  return a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
}

/** The text cut to `chars` characters, the last one an ellipsis when it doesn't fit. */
export function clip(text: string, chars: number): string {
  return text.length <= chars ? text : `${text.slice(0, chars - 1)}…`;
}

/** Desktop: room for labels on the edges. The gap fits a two-line label of up to 31 characters,
 * plus a step number, between the columns; three columns fit a 1118px panel. The pad leaves room
 * for a badge above a top-row box. */
export const FULL: Metrics = {
  nodeWidth: 200,
  nodeHeight: 44,
  rowGap: 16,
  columnGap: 240,
  belowGap: 80,
  pad: 12,
  labels: true,
};
/** Phone: boxes wide enough for a 22-character name, rows and columns far enough apart for a
 * finger to pick one edge, and no edge labels (a tap shows them in a card instead). Wider than a
 * phone: its panel scrolls sideways. */
export const TOUCH: Metrics = {
  nodeWidth: 176,
  nodeHeight: 44,
  rowGap: 20,
  columnGap: 120,
  belowGap: 80,
  pad: 12,
  labels: false,
};
