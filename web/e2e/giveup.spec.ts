import { expect, type Page, test } from "@playwright/test";

// Give up (DESIGN.md §3, functional 5): at any point in play, after a confirm, the game ends as
// gave up. Expected values by hand from fixtures/scenarios/fixture/EXPECTED.md ("Give up on any
// day: ended, gave up, last day = that day") and v1.json: the gave-up verdict line is "Fair
// enough. [leak:verdict-gave-up]"; the launderer is E, Fixture School of Motoring; the game
// opens on day 2 and the last playable day is 4 (k = 5).

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({ path: `test-results/screenshots/${name}-${project}.png`, fullPage: true });

const heading = (page: Page) => page.getByRole("heading", { level: 2 });
const giveUp = (page: Page) => page.getByRole("button", { name: "Give up" });
const confirm = (page: Page) => page.getByRole("button", { name: "Confirm give up" });
const question = (page: Page) => page.getByText("Give up this case? It ends as a loss.");
const sars = (page: Page) => page.getByRole("list", { name: "Your SARs" }).getByRole("listitem");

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
  await expect(heading(page)).toHaveText("Fair enough. [leak:verdict-gave-up]");
  await expect(page.getByRole("button", { name: "End day" })).toHaveCount(0);
  await expect(giveUp(page)).toHaveCount(0);
  await expect(page.getByRole("table")).toHaveCount(0);
  await shot(page, "verdict-gave-up", info.project.name);

  // The game is over for good: a reload comes back to the verdict.
  await page.reload();
  await expect(heading(page)).toHaveText("Fair enough. [leak:verdict-gave-up]");

  await page.getByRole("link", { name: "See the debrief" }).click();
  await expect(page.getByText("Gave up · ended on day 2")).toBeVisible();
  await expect(page.getByText("The launderer was Fixture School of Motoring.")).toBeVisible();
  await expect(page.getByText("You filed no SARs.")).toBeVisible();
});

test("giving up on the last day, after a wrong SAR", async ({ page }, info) => {
  await openTheGame(page);
  await page.getByRole("tab", { name: "Testmoor Athletic FC" }).click();
  await page.getByRole("button", { name: "File SAR on Testmoor Athletic FC" }).click();
  await page.getByRole("button", { name: "Confirm SAR" }).click();
  await expect(heading(page)).toHaveText("Day 3 · Saturday");
  await expect(page.getByText("1 SAR left")).toBeVisible();
  await page.getByRole("button", { name: "End day" }).click();
  await expect(heading(page)).toHaveText("Day 4 · Sunday");

  await giveUp(page).click();
  await confirm(page).click();
  await expect(heading(page)).toHaveText("Fair enough. [leak:verdict-gave-up]");
  // The SAR's result showed in day 3's banner; giving up didn't end the game on it.
  await expect(page.getByRole("status")).toHaveCount(0);

  await page.getByRole("link", { name: "See the debrief" }).click();
  await expect(page.getByText("Gave up · ended on day 4")).toBeVisible();
  await expect(sars(page)).toHaveCount(1);
  await expect(sars(page).first()).toContainText("Day 2 · Testmoor Athletic FC · Wrong");
  await shot(page, "debrief-gave-up", info.project.name);
});
