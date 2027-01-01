import type { Page } from "@playwright/test";
import { expect, test } from "./player";
import { A, client, D, decide, heading, openAt } from "./turns";

// The day window. Expected values are worked out by hand from
// fixtures/scenarios/fixture/v1.json.

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({ path: `test-results/screenshots/${name}-${project}.png`, fullPage: true });

const rows = (page: Page) => page.getByRole("table", { name: "Transactions" }).locator("tbody tr");
const windowPanel = (page: Page) => page.getByRole("region", { name: "Day window" });
const pressed = (page: Page) => windowPanel(page).locator('[aria-pressed="true"]');

test("the window moves the page back, and back to today", async ({ page }, info) => {
  await openAt(page, 3, D);
  await page.getByRole("button", { name: "Every payment" }).click();
  // D (Test Travel) through day 3: 8 rows with the school trip's t38 and t39.
  await expect(pressed(page)).toHaveText("Day 3");
  await expect(windowPanel(page)).not.toContainText("Looking back");
  await expect(rows(page)).toHaveCount(8);
  await shot(page, "window-today", info.project.name);

  await windowPanel(page).getByRole("button", { name: "Day 1", exact: true }).click();
  // Day 1 only: t02 and t06. The game itself stays on day 3.
  await expect(windowPanel(page)).toContainText("Looking back at day 1, Thursday.");
  await expect(rows(page)).toHaveCount(2);
  await expect(heading(page)).toHaveText("Day 3 · Saturday");
  await shot(page, "window-day-1", info.project.name);

  await page.getByRole("button", { name: "Back to today" }).click();
  await expect(pressed(page)).toHaveText("Day 3");
  await expect(rows(page)).toHaveCount(8);
  await expect(page.getByRole("button", { name: "Back to today" })).toHaveCount(0);
});

test("the next client opens on today", async ({ page }) => {
  await openAt(page, 3, A);
  await windowPanel(page).getByRole("button", { name: "Day 1", exact: true }).click();
  await expect(pressed(page)).toHaveText("Day 1");
  await decide(page, A, "Keep watching");
  await expect(client(page).getByRole("heading")).toHaveText(D);
  await expect(pressed(page)).toHaveText("Day 3");
});
