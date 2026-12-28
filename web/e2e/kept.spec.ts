import type { Page } from "@playwright/test";
import { expect, test } from "./player";
import { choice, decide, endTheDay, reasonBox } from "./decide";

// Unfinished decisions survive a refresh (PRD §3.2, DESIGN.md §4): kept on the device per game and
// day, never sent to the server, and cleared when the day ends. Expected values from
// fixtures/scenarios/fixture/EXPECTED.md and v1.json: A is Test Street Bakery, C is Testmoor
// Athletic FC (innocent, so a SAR on it clears it the next morning), D is Test Travel; the game
// opens at the end of day 2, a Friday.

const A = "Test Street Bakery";
const C = "Testmoor Athletic FC";
const D = "Test Travel";

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({
    path: `test-results/screenshots/${name}-${project}.png`,
    fullPage: true,
    animations: "disabled",
  });

const heading = (page: Page) => page.getByRole("heading", { level: 2 });
const tab = (page: Page, name: string) => page.getByRole("tab", { name });

/** The keys of the day's kept choices in the page's storage. */
const keptKeys = (page: Page) =>
  page.evaluate(() => Object.keys(localStorage).filter((k) => k.startsWith("ftml.choices.")));

test("the day's unfinished decisions come back after a reload, and go when the day ends", async ({
  page,
}, info) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Start" }).click();
  await page.getByRole("button", { name: "Start day 2" }).click();
  await expect(heading(page)).toHaveText("Day 2 · Friday");

  await decide(page, A, "Close", "Same supplier, same amounts, both days.");
  await decide(page, C, "Report", "Strangers paying in once.");
  // Unfinished: a close with no reason yet.
  await decide(page, D, "Close");
  await expect(page.getByText(`Tonight: close ${A}, report ${C}, close ${D}.`)).toBeVisible();

  await page.reload();
  await expect(heading(page)).toHaveText("Day 2 · Friday");
  // The open tab comes back from the URL, the choices from the device.
  await expect(tab(page, D)).toHaveAttribute("aria-selected", "true");
  await expect(choice(page, D, "Close")).toBeChecked();
  await expect(reasonBox(page, "Close")).toHaveValue("");
  await expect(page.getByText(`Add a reason for ${D} to end the day.`)).toBeVisible();
  await expect(page.getByText(`Tonight: close ${A}, report ${C}, close ${D}.`)).toBeVisible();
  await expect(tab(page, A)).toContainText("· Close");
  await expect(tab(page, C)).toContainText("· Report");
  await shot(page, "kept-after-reload", info.project.name);
  await tab(page, A).click();
  await expect(choice(page, A, "Close")).toBeChecked();
  await expect(reasonBox(page, "Close")).toHaveValue("Same supplier, same amounts, both days.");
  await tab(page, C).click();
  await expect(choice(page, C, "Report")).toBeChecked();
  await expect(reasonBox(page, "Report")).toHaveValue("Strangers paying in once.");

  // Back to EDD for D: that's kept too.
  await decide(page, D, "Keep watching");
  await page.reload();
  await expect(choice(page, D, "Keep watching")).toBeChecked();
  await expect(page.getByText(`Tonight: close ${A}, report ${C}.`)).toBeVisible();

  await endTheDay(page);
  await expect(heading(page)).toHaveText("Day 3 · Saturday");
  expect(await keptKeys(page)).toEqual([]);
  await page.reload();
  await expect(heading(page)).toHaveText("Day 3 · Saturday");
  await expect(page.getByText("You'll keep watching everyone tonight.")).toBeVisible();
  await expect(tab(page, D)).not.toContainText("·");
  await expect(choice(page, D, "Keep watching")).toBeChecked();
  expect(await keptKeys(page)).toEqual([]);
  await shot(page, "kept-next-day", info.project.name);
});
