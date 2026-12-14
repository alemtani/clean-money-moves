// Layout for the money chart: plain numbers, drawn as SVG by MoneyChart.
import type { DailyTotals } from "../api/generated/DailyTotals";

/** Each day's column, in px. The chart keeps this width and scrolls sideways (no squeezing). */
export const DAY_WIDTH = 56;
/** Room for the scale's labels, left of day 1. */
export const AXIS_WIDTH = 56;
/** The plot's height, in px, from the top of the scale to the bottom. */
export const CHART_HEIGHT = 200;

/** The closest a scale label comes to the zero label, in px, so the two don't overlap. */
const MIN_TICK_GAP = 16;

export type ChartDay = {
  day: number;
  /** The column's left edge. */
  x: number;
  inY: number;
  inH: number;
  outY: number;
  outH: number;
  netY: number;
};

export type ChartLayout = {
  width: number;
  zeroY: number;
  ticks: { usd: number; y: number }[];
  days: ChartDay[];
};

/** Money in above zero, money out below, and net flow on the same scale. Each side of zero is
 * rounded up to 1, 2 or 5 times a power of ten, to cover the largest of in, out and net flow.
 * A side too small to label apart from zero goes unlabelled. */
export function chartLayout(days: DailyTotals[]): ChartLayout {
  const up = roundUp(Math.max(0, ...days.map((d) => Math.max(d.money_in_usd, d.net_flow_usd))));
  const down = roundUp(Math.max(0, ...days.map((d) => Math.max(d.money_out_usd, -d.net_flow_usd))));
  const perUsd = up + down === 0 ? 0 : CHART_HEIGHT / (up + down);
  const zeroY = up + down === 0 ? CHART_HEIGHT / 2 : up * perUsd;
  const y = (usd: number) => zeroY - usd * perUsd;
  const ticks = [up, 0, -down]
    .filter((usd, i) => i === 1 || Math.abs(y(usd) - zeroY) >= MIN_TICK_GAP)
    .map((usd) => ({ usd, y: y(usd) }));
  return {
    width: AXIS_WIDTH + days.length * DAY_WIDTH,
    zeroY,
    ticks,
    days: days.map((d, i) => ({
      day: d.day,
      x: AXIS_WIDTH + i * DAY_WIDTH,
      inY: y(d.money_in_usd),
      inH: d.money_in_usd * perUsd,
      outY: zeroY,
      outH: d.money_out_usd * perUsd,
      netY: y(d.net_flow_usd),
    })),
  };
}

/** The smallest 1, 2 or 5 times a power of ten at or above `usd`; zero stays zero. */
function roundUp(usd: number): number {
  if (usd <= 0) return 0;
  const power = 10 ** Math.floor(Math.log10(usd));
  return [1, 2, 5, 10].map((m) => m * power).find((step) => step >= usd)!;
}
