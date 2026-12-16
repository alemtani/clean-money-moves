import { type KeyboardEvent, useId, useLayoutEffect, useRef } from "react";
import {
  type Box,
  clip,
  type Curve,
  type GraphEdge,
  type GraphInput,
  type GraphNode,
  layoutGraph,
  type Metrics,
  pointAt,
} from "./layout";

/** The id of the edge selected, if any: only edges are selectable. */
export type GraphSelection = string | null;

// Character widths of JetBrains Mono at the sizes drawn: 12px names, 11px subtitles and labels.
const NAME_CHAR = 7.25;
const SMALL_CHAR = 6.65;
const TONES = ["normal", "muted", "hidden", "laundering", "cashout"] as const;

/** A layered graph in plain SVG at its natural size; its panel scrolls sideways. Each edge is a
 * button: selecting it (click, tap, Enter or Space) calls `onSelect`, and selecting it again clears
 * the selection. The boxes are pictures with names, not buttons. The panel opens scrolled to centre
 * the box `centre` (on a phone, where the graph is wider than the screen), and again whenever the
 * title changes, as it does with the client or the day; otherwise the scroll is the player's. */
export function LayeredGraph({
  input,
  metrics,
  title,
  selected = null,
  onSelect,
  centre,
}: {
  input: GraphInput;
  metrics: Metrics;
  title: string;
  centre?: string;
  selected?: GraphSelection;
  onSelect?: (selection: GraphSelection) => void;
}) {
  const marker = useId();
  const layout = layoutGraph(input, metrics);
  const scroller = useRef<HTMLDivElement>(null);
  const middle = centre === undefined ? undefined : layout.nodes.get(centre);
  const centreX = middle && middle.x + middle.w / 2;
  useLayoutEffect(() => {
    const el = scroller.current;
    if (el && centreX !== undefined) el.scrollLeft = centreX - el.clientWidth / 2;
  }, [title, centreX]);
  const nodes = [...input.columns.flat(), ...(input.below ?? [])];
  const names = new Map(nodes.map((n) => [n.id, n.name]));
  const toggle = (id: string) => onSelect?.(selected === id ? null : id);
  const select = (id: string) => ({
    role: "button",
    tabIndex: 0,
    "aria-pressed": selected === id,
    onClick: () => toggle(id),
    onKeyDown: (e: KeyboardEvent) => {
      if (e.key !== "Enter" && e.key !== " ") return;
      e.preventDefault();
      toggle(id);
    },
  });
  const drawn = input.edges.flatMap((e) => {
    const curve = layout.edges.get(e.id);
    return curve ? [{ e, curve }] : [];
  });
  return (
    <div className="graph-scroll" ref={scroller}>
      <svg
        className="layered-graph"
        width={layout.width}
        height={layout.height}
        viewBox={`0 0 ${layout.width} ${layout.height}`}
        role="group"
        aria-label={title}
      >
        <defs>
          {TONES.map((tone) => (
            <marker
              key={tone}
              id={`${marker}-${tone}`}
              className={`arrow-${tone}`}
              viewBox="0 0 10 10"
              refX="9"
              refY="5"
              markerUnits="userSpaceOnUse"
              markerWidth="9"
              markerHeight="9"
              orient="auto-start-reverse"
            >
              <path d="M0,0 L10,5 L0,10 z" />
            </marker>
          ))}
        </defs>
        {input.group && layout.group && <Group label={input.group.label} box={layout.group} />}
        {drawn.map(({ e, curve }) => (
          <g
            key={e.id}
            className={`edge edge-${e.tone}${selected === e.id ? " selected" : ""}`}
            aria-label={edgeName(e, names)}
            {...select(e.id)}
          >
            <path d={pathOf(curve)} strokeWidth={e.width} markerEnd={`url(#${marker}-${e.tone})`} />
            <path d={pathOf(curve)} className="edge-hit" />
          </g>
        ))}
        {nodes.map((n) => {
          const box = layout.nodes.get(n.id);
          return (
            box && (
              <g key={n.id} className={`node node-${n.tone}`} role="img" aria-label={nodeName(n)}>
                <NodeBox node={n} box={box} />
              </g>
            )
          );
        })}
        {drawn.map(({ e, curve }) => (
          <EdgeLabel key={e.id} edge={e} curve={curve} text={metrics.labels} />
        ))}
      </svg>
    </div>
  );
}

function Group({ label, box }: { label: string; box: Box }) {
  return (
    <g className="graph-group">
      <rect x={box.x} y={box.y} width={box.w} height={box.h} rx={4} />
      <text x={box.x + 10} y={box.y + 19}>
        {clip(label.toUpperCase(), Math.floor((box.w - 20) / NAME_CHAR))}
      </text>
    </g>
  );
}

/** A box with its name and subtitle; a badge sits on its top edge, mostly above it, clear of the
 * name. */
function NodeBox({ node, box }: { node: GraphNode; box: Box }) {
  const badge = node.badge;
  const badgeWidth = badge ? badge.text.length * 6.5 + 12 : 0;
  return (
    <>
      <rect x={box.x} y={box.y} width={box.w} height={box.h} rx={3} />
      <text className="node-name" x={box.x + 10} y={box.y + 18}>
        {clip(node.name, Math.floor((box.w - 16) / NAME_CHAR))}
      </text>
      {node.sub && (
        <text className="node-sub" x={box.x + 10} y={box.y + box.h - 9}>
          {clip(node.sub, Math.floor((box.w - 16) / SMALL_CHAR))}
        </text>
      )}
      {badge && (
        <g className={`badge badge-${badge.tone}`}>
          <rect
            x={box.x + box.w - badgeWidth - 6}
            y={box.y - 12}
            width={badgeWidth}
            height={16}
            rx={8}
          />
          <text x={box.x + box.w - badgeWidth / 2 - 6} y={box.y} textAnchor="middle">
            {badge.text}
          </text>
        </g>
      )}
    </>
  );
}

/** The edge's label lines on a plate at `labelAt` along it, and its step number if it has one.
 * Without room for text (`text` false) only the step number is drawn. */
function EdgeLabel({ edge, curve, text }: { edge: GraphEdge; curve: Curve; text: boolean }) {
  const [x, y] = pointAt(curve, edge.labelAt ?? 0.5);
  const lines = text ? (edge.short ?? edge.label) : [];
  if (lines.length === 0 && edge.step === undefined) return null;
  const step = edge.step === undefined ? 0 : 20;
  const w = Math.max(0, ...lines.map((l) => l.length * SMALL_CHAR)) + 12 + step;
  const h = lines.length === 0 ? 18 : 15 * lines.length + 6;
  // Kept between the edge's ends when it fits there, clear of the boxes it joins. On an edge to
  // or from the row underneath, which runs straight up or down, it sits beside the line: left of
  // one going up, right of one going down, so the two edges of a counterparty both ways don't meet.
  const [lo, hi] = [Math.min(curve[0][0], curve[3][0]), Math.max(curve[0][0], curve[3][0])];
  const upright = curve[0][0] === curve[3][0];
  const beside = curve[3][1] < curve[0][1] ? x - 6 - w : x + 6;
  const between = Math.min(Math.max(x - w / 2, lo + 4), hi - 4 - w);
  const left = upright ? beside : hi - lo >= w + 8 ? between : x - w / 2;
  return (
    <g className={`edge-label edge-${edge.tone}`} aria-hidden="true">
      {lines.length > 0 && <rect x={left} y={y - h / 2} width={w} height={h} rx={3} />}
      {edge.step !== undefined && (
        <g className="step">
          <circle cx={left + 13} cy={y} r={8} />
          <text x={left + 13} y={y + 3.5} textAnchor="middle">
            {edge.step}
          </text>
        </g>
      )}
      {lines.map((line, i) => (
        <text
          key={i}
          x={left + 6 + step}
          y={y - h / 2 + 15 + 15 * i}
          className={i === 0 ? "first" : undefined}
        >
          {line}
        </text>
      ))}
    </g>
  );
}

function pathOf([p0, c1, c2, p3]: Curve): string {
  return `M${p0.join(",")} C${c1.join(",")} ${c2.join(",")} ${p3.join(",")}`;
}

function nodeName(n: GraphNode): string {
  return [n.name, n.sub, n.badge?.text, n.tone === "muted" ? "muted" : undefined]
    .filter((part) => part !== undefined)
    .join(", ");
}

function edgeName(e: GraphEdge, names: Map<string, string>): string {
  const ends = `${names.get(e.from) ?? e.from} to ${names.get(e.to) ?? e.to}`;
  return [ends, ...e.label].join(", ");
}
