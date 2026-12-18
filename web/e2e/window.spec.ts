import { expect, type Page, test } from "@playwright/test";

// The day window and the money chart. Expected values are worked out by hand from
// fixtures/scenarios/fixture/v1.json and EXPECTED.md ("Daily totals (USD)").

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({ path: `test-results/screenshots/${name}-${project}.png`, fullPage: true });

const rows = (page: Page) => page.getByRole("table", { name: "Transactions" }).locator("tbody tr");
const tab = (page: Page, name: string) => page.getByRole("tab", { name, exact: true });
const slider = (page: Page) => page.getByRole("slider", { name: "Through day" });
const windowPanel = (page: Page) => page.getByRole("region", { name: "Day window" });
const chart = (page: Page) => page.getByRole("region", { name: "Money in and out" });
const chartDays = (page: Page) => chart(page).locator("[data-day]");

async function playTo(page: Page, days: string[]) {
  await page.goto("/");
  await page.getByRole("button", { name: "Start" }).click();
  await page.getByRole("button", { name: "Start day 2" }).click();
  // The raw feed: one row per transaction.
  await page.getByRole("button", { name: "Raw feed" }).click();
  for (const day of days) {
    await page.getByRole("button", { name: "End day" }).click();
    await expect(page.getByRole("heading", { level: 2 })).toHaveText(day);
  }
}

test("the window moves the chart and table back, across tabs, and back to today", async ({
  page,
}, info) => {
  await playTo(page, ["Day 3 · Saturday"]);
  // A (Test Street Bakery) through day 3: 7 rows; net flow −1,125 − 1,125 − 1,100 = −3,350.
  await expect(windowPanel(page)).toContainText("Through day 3 · Saturday");
  await expect(windowPanel(page)).toContainText("Today");
  await expect(rows(page)).toHaveCount(7);
  await expect(chartDays(page)).toHaveCount(3);
  await expect(chart(page)).toContainText("Net flow since day 1: -$3,350");
  await shot(page, "window-today", info.project.name);

  await slider(page).fill("1");
  // Day 1 only: t01 and t07, net flow −1,125. The game itself stays on day 3.
  await expect(windowPanel(page)).toContainText("Through day 1 · Thursday");
  await expect(rows(page)).toHaveCount(2);
  await expect(chartDays(page)).toHaveCount(1);
  await expect(chart(page)).toContainText("Net flow since day 1: -$1,125");
  await expect(page.getByRole("heading", { level: 2 })).toHaveText("Day 3 · Saturday");

  // Another tab keeps the window: D (Test Travel) on day 1 is t02 and t06, net 625 − 700 = −75.
  await tab(page, "Test Travel").click();
  await expect(windowPanel(page)).toContainText("Through day 1 · Thursday");
  await expect(rows(page)).toHaveCount(2);
  await expect(chart(page)).toContainText("Net flow since day 1: -$75");
  await shot(page, "window-day-1", info.project.name);

  await page.getByRole("button", { name: "Back to today" }).click();
  // D through day 3: 8 rows with the school trip's t38 and t39; net −75 − 75 + 1,525 = 1,375
  // (EXPECTED.md, daily totals).
  await expect(windowPanel(page)).toContainText("Through day 3 · Saturday");
  await expect(rows(page)).toHaveCount(8);
  await expect(chart(page)).toContainText("Net flow since day 1: +$1,375");
  await expect(page.getByRole("button", { name: "Back to today" })).toHaveCount(0);

  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBe(0);
});

test("tapping a chart day moves the window; End day goes back to today", async ({ page }) => {
  await playTo(page, []);
  await chartDays(page).first().click();
  // A on day 1: t01 and t07.
  await expect(windowPanel(page)).toContainText("Through day 1 · Thursday");
  await expect(slider(page)).toHaveValue("1");
  await expect(rows(page)).toHaveCount(2);

  await page.getByRole("button", { name: "End day" }).click();
  await expect(page.getByRole("heading", { level: 2 })).toHaveText("Day 3 · Saturday");
  // The new day opens on today: A's 7 rows through day 3.
  await expect(windowPanel(page)).toContainText("Through day 3 · Saturday");
  await expect(rows(page)).toHaveCount(7);
});
