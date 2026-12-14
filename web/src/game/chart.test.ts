import { describe, expect, it } from "vitest";
import type { DailyTotals } from "../api/generated/DailyTotals";
import { AXIS_WIDTH, CHART_HEIGHT, DAY_WIDTH, chartLayout } from "./chart";

// Daily totals (USD) from fixtures/scenarios/fixture/EXPECTED.md, worked out by hand.
const totals = (day: number, money_in_usd: number, money_out_usd: number, net_flow_usd: number) =>
  ({ day, money_in_usd, money_out_usd, net_flow_usd }) as DailyTotals;
const c = [totals(1, 1187.5, 0, 1187.5), totals(2, 2437.5, 0, 3625), totals(3, 62.5, 2200, 1487.5)];
const b = [totals(1, 2500, 0, 2500), totals(2, 0, 0, 2500), totals(3, 0, 1025, 1475)];
const a = [totals(1, 125, 1250, -1125), totals(2, 125, 1250, -2250), totals(3, 150, 1250, -3350)];
const e = [totals(1, 625, 700, -75), totals(2, 625, 700, -150), totals(3, 625, 700, -225)];

describe("chartLayout", () => {
  // C, days 1–3: the most above zero is net flow $3,625, so the scale goes up to $5,000; the most
  // below is $2,200 out, so down to $5,000 too. 200 px for $10,000 is 0.02 px per dollar.
  const layout = chartLayout(c);

  it("rounds the scale out to 1, 2 or 5 times a power of ten each side of zero", () => {
    expect(layout.zeroY).toBe(100);
    expect(layout.ticks).toEqual([
      { usd: 5000, y: 0 },
      { usd: 0, y: 100 },
      { usd: -5000, y: CHART_HEIGHT },
    ]);
  });

  it("draws money in above zero and money out below it", () => {
    const [d1, d2, d3] = layout.days;
    expect([d1!.inY, d1!.inH, d1!.outH]).toEqual([76.25, 23.75, 0]);
    expect([d2!.inY, d2!.inH]).toEqual([51.25, 48.75]);
    expect([d3!.inH, d3!.outY, d3!.outH]).toEqual([1.25, 100, 44]);
  });

  it("puts net flow since day 1 on the same scale", () => {
    expect(layout.days.map((d) => d.netY)).toEqual([76.25, 27.5, 70.25]);
  });

  it("gives each day a fixed width after the axis, so the chart keeps its natural width", () => {
    expect(layout.days.map((d) => d.x)).toEqual([
      AXIS_WIDTH,
      AXIS_WIDTH + DAY_WIDTH,
      AXIS_WIDTH + 2 * DAY_WIDTH,
    ]);
    expect(layout.width).toBe(AXIS_WIDTH + 3 * DAY_WIDTH);
  });

  it("keeps net flow level over a quiet day", () => {
    const [d1, d2] = chartLayout(b).days;
    expect(d2!.netY).toBe(d1!.netY);
    expect([d2!.inH, d2!.outH]).toEqual([0, 0]);
  });

  it("draws a negative net flow below zero", () => {
    const layout = chartLayout(e);
    expect(layout.days[2]!.netY).toBeGreaterThan(layout.zeroY);
  });

  it("leaves out a scale label too close to zero to read", () => {
    // A, days 1–3: up to $200 (in $150), down to $5,000 (net −$3,350). $200 is 7.4 px above zero.
    expect(chartLayout(a).ticks.map((t) => t.usd)).toEqual([0, -5000]);
  });

  it("puts zero in the middle when nothing has moved", () => {
    const layout = chartLayout([totals(1, 0, 0, 0)]); // D, day 1
    expect(layout.zeroY).toBe(CHART_HEIGHT / 2);
    expect(layout.days[0]).toMatchObject({ inH: 0, outH: 0, netY: CHART_HEIGHT / 2 });
    expect(layout.ticks).toEqual([{ usd: 0, y: CHART_HEIGHT / 2 }]);
  });
});
