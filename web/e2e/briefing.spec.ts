import type { Page } from "@playwright/test";
import { expect, test } from "./player";

// The briefing is a pop-up over day 2, where the game opens: the case's story, and nothing to learn
// first. It reopens from the case line on any day.

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({ path: `test-results/screenshots/${name}-${project}.png` });

const briefing = (page: Page) => page.getByRole("dialog", { name: "Briefing" });
const day = (page: Page) => page.getByRole("heading", { level: 2, name: /^Day / });

async function start(page: Page) {
  await page.goto("/");
  await page.getByRole("button", { name: "Start", exact: true }).click();
  await expect(briefing(page)).toBeVisible();
}

test("starting a case opens on its story and a Start button, nothing else", async ({
  page,
}, info) => {
  await start(page);
  await expect(briefing(page).locator("p, summary, li, h1, button")).toHaveText([
    "Five on Fixture Street",
    "Word is that one of your five clients is moving money for a syndicate. Find them before the money's gone.",
    "Start day 2",
  ]);
  await expect(page).toHaveURL(/#\/games\/[^/]+$/);
  await shot(page, "briefing", info.project.name);

  await briefing(page).getByRole("button", { name: "Start day 2" }).click();
  await expect(briefing(page)).toBeHidden();
  await expect(day(page)).toHaveText("Day 2 · Friday");
});

test("Escape closes the briefing, and Back from the day goes to the case list", async ({
  page,
}) => {
  await start(page);
  await page.keyboard.press("Escape");
  await expect(briefing(page)).toBeHidden();
  await expect(day(page)).toHaveText("Day 2 · Friday");
  await page.goBack();
  await expect(page.getByRole("heading", { name: "Your cases" })).toBeVisible();
});

test("Back closes the briefing", async ({ page }) => {
  await start(page);
  await page.goBack();
  await expect(briefing(page)).toBeHidden();
  await expect(day(page)).toHaveText("Day 2 · Friday");
});

test("a refresh keeps the briefing open", async ({ page }) => {
  await start(page);
  await page.reload();
  await expect(briefing(page)).toBeVisible();
});

test("the briefing reopens later, from the case line", async ({ page }) => {
  await start(page);
  await briefing(page).getByRole("button", { name: "Start day 2" }).click();
  await page.getByRole("button", { name: "End day" }).click();
  await expect(day(page)).toHaveText("Day 3 · Saturday");

  await page.getByRole("button", { name: "Briefing" }).click();
  await expect(briefing(page)).toBeVisible();
  await expect(briefing(page)).toContainText("Word is that one of your five clients");
  await briefing(page).getByRole("button", { name: "Close" }).click();
  await expect(day(page)).toHaveText("Day 3 · Saturday");
});
