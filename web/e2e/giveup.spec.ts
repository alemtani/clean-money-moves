import type { Page } from "@playwright/test";
import { expect, test } from "./player";
import { decide, endTheDay } from "./decide";

// Give up (DESIGN.md §3, functional 5): at any point in play, after a confirm, the game ends as
// gave up. Expected values by hand from fixtures/scenarios/fixture/EXPECTED.md ("Give up on any
// day: ended, gave up, last day = that day") and v1.json: the launderer is E, Fixture School of
// Motoring; the game opens on day 2 and the last playable day is 4 (k = 5).

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({ path: `test-results/screenshots/${name}-${project}.png`, fullPage: true });

const heading = (page: Page) => page.getByRole("heading", { level: 2 });
const giveUp = (page: Page) => page.getByRole("button", { name: "Give up" });
const confirm = (page: Page) => page.getByRole("button", { name: "Confirm give up" });
const question = (page: Page) => page.getByText("Give up this case? It ends as a loss.");
const trail = (page: Page) =>
  page.getByRole("list", { name: "The trail", exact: true }).getByRole("listitem");

async function openTheGame(page: Page) {
  await page.goto("/");
  await page.getByRole("button", { name: "Start" }).click();
  await page.getByRole("button", { name: "Start day 2" }).click();
  await expect(heading(page)).toHaveText("Day 2 · Friday");
}

test("giving up on day 2 asks first; cancel keeps playing", async ({ page }, info) => {
  await openTheGame(page);
  await giveUp(page).click();
  await expect(question(page)).toBeVisible();
  await shot(page, "give-up-confirm", info.project.name);

  await page.getByRole("button", { name: "Cancel" }).click();
  await expect(question(page)).toHaveCount(0);
  await expect(heading(page)).toHaveText("Day 2 · Friday");
  await expect(page.getByRole("button", { name: "End day" })).toBeVisible();

  await giveUp(page).click();
  await confirm(page).click();
  await expect(heading(page)).toHaveText("You gave up");
  await expect(page.getByText("The case is closed, and the launderer got away.")).toBeVisible();
  await expect(page.getByRole("button", { name: "End day" })).toHaveCount(0);
  await expect(giveUp(page)).toHaveCount(0);
  await expect(page.getByRole("table")).toHaveCount(0);
  await shot(page, "verdict-gave-up", info.project.name);

  // The game is over for good: a reload comes back to the verdict.
  await page.reload();
  await expect(heading(page)).toHaveText("You gave up");

  await page.getByRole("link", { name: "See the debrief" }).click();
  await expect(page.getByText("It was Fixture School of Motoring.")).toBeVisible();
  await expect(trail(page).last()).toContainText("Day 2");
  await expect(trail(page).last()).toContainText("You gave up.");
});

test("giving up on the last day, after a wrong SAR", async ({ page }, info) => {
  await openTheGame(page);
  await decide(page, "Testmoor Athletic FC", "Report", "Many senders in one day.");
  await endTheDay(page);
  await expect(heading(page)).toHaveText("Day 3 · Saturday");
  await expect(page.getByText("1 report left")).toBeVisible();
  await page.getByRole("button", { name: "End day" }).click();
  await expect(heading(page)).toHaveText("Day 4 · Sunday");

  await giveUp(page).click();
  await confirm(page).click();
  await expect(heading(page)).toHaveText("You gave up");
  // The SAR's result showed in day 3's banner; giving up didn't end the game on it.
  await expect(page.getByRole("status")).toHaveCount(0);

  await page.getByRole("link", { name: "See the debrief" }).click();
  await expect(trail(page).last()).toContainText("Day 4");
  await expect(trail(page).last()).toContainText("You gave up.");
  await expect(page.getByRole("list", { name: "The other four" })).toContainText(
    "You reported this client on day 2, and they were innocent.",
  );
  await shot(page, "debrief-gave-up", info.project.name);
});
