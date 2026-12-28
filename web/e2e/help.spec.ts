import type { Page } from "@playwright/test";
import { expect, test } from "./player";

// Help: one short pop-up page, over the case list or any game screen.

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({ path: `test-results/screenshots/${name}-${project}.png` });

const help = (page: Page) => page.getByRole("dialog", { name: "Help" });

async function openHelp(page: Page) {
  await page.goto("/");
  await page.getByRole("button", { name: "How to play" }).click();
  await expect(help(page)).toBeVisible();
}

test("help is one page: the rules, what to look for and the credits", async ({ page }, info) => {
  await openHelp(page);
  await expect(help(page).getByRole("listitem")).toHaveText([
    "Each day, look at every client, then keep watching, close or report each one.",
    "Check their money against their card.",
    "Alerts are leads, and many are false alarms.",
    "You get two reports, one per day.",
    "Every close and report needs a reason, and it counts towards your score.",
    "New payers who pay once and never come back.",
    "Money that comes in and soon goes out again.",
    "A change that lasts for days, not one busy day.",
    "Activity the client's card doesn't explain.",
  ]);
  await expect(help(page).locator("details")).toHaveCount(0);
  // The dataset's licence asks for the credit and the link.
  await expect(help(page).getByRole("link", { name: "AMLworld" })).toBeVisible();
  await expect(help(page).getByRole("link", { name: "CDLA-Sharing 1.0" })).toHaveAttribute(
    "href",
    "https://cdla.dev/sharing-1-0/",
  );
  await shot(page, "help", info.project.name);
});

test("Close, Escape and Back each close help", async ({ page }) => {
  await openHelp(page);
  await help(page).getByRole("button", { name: "Close" }).click();
  await expect(help(page)).toBeHidden();

  await page.getByRole("button", { name: "How to play" }).click();
  await page.keyboard.press("Escape");
  await expect(help(page)).toBeHidden();

  await page.getByRole("button", { name: "How to play" }).click();
  await page.goBack();
  await expect(help(page)).toBeHidden();
  await expect(page.getByRole("heading", { name: "Your cases" })).toBeVisible();
});

test("help opens over the day view and closes onto the same tab", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Start", exact: true }).click();
  await page.getByRole("button", { name: "Start day 2" }).click();
  await page.getByRole("tab", { name: "Fixture School of Motoring", exact: true }).click();

  await page.getByRole("button", { name: "Help" }).click();
  await expect(help(page).getByRole("heading", { level: 1 })).toHaveText("How to play");
  await help(page).getByRole("button", { name: "Close" }).click();

  await expect(page.getByRole("heading", { level: 2 }).first()).toHaveText("Day 2 · Friday");
  await expect(
    page.getByRole("tab", { name: "Fixture School of Motoring", exact: true }),
  ).toHaveAttribute("aria-selected", "true");
});
