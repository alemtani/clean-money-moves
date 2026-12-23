import type { DailyTotals } from "../api/generated/DailyTotals";
import { AXIS_WIDTH, CHART_HEIGHT, DAY_WIDTH, chartLayout } from "./chart";

const TOP = 12; // room above the scale for its top label
const BOTTOM = 26; // room under the plot for the day labels
const BAR = 14;

const usd = new Intl.NumberFormat("en-US", {
  style: "currency",
  currency: "USD",
  maximumFractionDigits: 0,
  signDisplay: "exceptZero",
});
const scale = new Intl.NumberFormat("en-US", {
  style: "currency",
  currency: "USD",
  notation: "compact",
  signDisplay: "exceptZero",
});

/** One client's money in (above zero) and out (below) per day in USD, and net flow since day 1
 * as a line, through the window's day, which is highlighted. Tapping a day moves the window
 * there. Net flow, never balance: the data has no opening balances (DECISIONS.md). */
export function MoneyChart({
  days,
  selected,
  onPick,
}: {
  days: DailyTotals[];
  selected: number;
  onPick: (day: number) => void;
}) {
  const net = days.at(-1)?.net_flow_usd ?? 0;
  return (
    <section aria-label="Money in and out" className="money-chart">
      <h4>Money in · money out · USD</h4>
      <p>
        Net flow since day 1: <strong className="net">{usd.format(net)}</strong>
      </p>
      <div className="chart-scroll">
        <Plot days={days} selected={selected} onPick={onPick} />
      </div>
      <p className="legend">
        <span className="in">money in</span> <span className="out">money out</span>{" "}
        <span className="net">net flow since day 1</span>
      </p>
      <p className="note">
        Net flow, not balance: there are no opening balances. Tap a day to look back at it.
      </p>
    </section>
  );
}

/** The SVG: the scale, a column per day (in and out bars, the day's label, a tap target), and
 * net flow as a line over them. */
function Plot({
  days,
  selected,
  onPick,
}: {
  days: DailyTotals[];
  selected: number;
  onPick: (day: number) => void;
}) {
  const layout = chartLayout(days);
  const mid = (x: number) => x + DAY_WIDTH / 2;
  return (
    <svg
      role="img"
      aria-label={`Money in, money out and net flow, days 1 to ${days.length}`}
      width={layout.width}
      height={TOP + CHART_HEIGHT + BOTTOM}
    >
      <g transform={`translate(0 ${TOP})`}>
        {layout.ticks.map((t) => (
          <g key={t.usd} className={t.usd === 0 ? "zero" : "tick"}>
            <line x1={AXIS_WIDTH - 6} x2={layout.width} y1={t.y} y2={t.y} />
            <text x={AXIS_WIDTH - 10} y={t.y + 4} textAnchor="end">
              {t.usd === 0 ? "$0" : scale.format(t.usd)}
            </text>
          </g>
        ))}
        {layout.days.map((d) => (
          <g
            key={d.day}
            data-day={d.day}
            className={d.day === selected ? "day selected" : "day"}
            onClick={() => onPick(d.day)}
          >
            <rect
              className="hit"
              x={d.x + 2}
              y={-TOP}
              width={DAY_WIDTH - 4}
              height={TOP + CHART_HEIGHT + BOTTOM}
            />
            <rect className="in" x={mid(d.x) - BAR - 1} y={d.inY} width={BAR} height={d.inH} />
            <rect className="out" x={mid(d.x) + 1} y={d.outY} width={BAR} height={d.outH} />
            <text x={mid(d.x)} y={CHART_HEIGHT + 18} textAnchor="middle">
              d{d.day}
            </text>
          </g>
        ))}
        <polyline
          className="net"
          points={layout.days.map((d) => `${mid(d.x)},${d.netY}`).join(" ")}
        />
        {layout.days.map((d) => (
          <circle key={d.day} className="net" cx={mid(d.x)} cy={d.netY} r={3} />
        ))}
      </g>
    </svg>
  );
}
