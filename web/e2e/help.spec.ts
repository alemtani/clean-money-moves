import type { Page } from "@playwright/test";
import { expect, test } from "./player";
import { client, D, openAt } from "./turns";

// Help: one short pop-up page, over the case list or any game screen.

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({ path: `test-results/screenshots/${name}-${project}.png` });

const help = (page: Page) => page.getByRole("dialog", { name: "Help" });

async function openHelp(page: Page) {
  await page.goto("/");
  await page.getByRole("button", { name: "How to play" }).click();
  await expect(help(page)).toBeVisible();
}

test("help is one page: the rules and the credits", async ({ page }, info) => {
  await openHelp(page);
  await expect(help(page).getByRole("listitem")).toHaveText([
    "Clients with alerts come to you one at a time. Close, keep watching or report each one.",
    "Each day lasts two minutes, except in practice. Anyone you don't get to, you keep watching.",
    "Check their money against their card.",
    "Alerts are leads, and many are false alarms.",
    "You get two reports, one per day.",
    "Closing someone settles the alerts they have now. They come back if a new one goes off.",
    "Catching the launderer early counts most. Each alert you close adds to your score.",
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

test("help opens over the client in front and closes onto them", async ({ page }) => {
  await openAt(page, 1, D);
  await page.getByRole("button", { name: "Help" }).click();
  await expect(help(page).getByRole("heading", { level: 1 })).toHaveText("How to play");
  await help(page).getByRole("button", { name: "Close" }).click();
  await expect(help(page)).toBeHidden();
  await expect(client(page).getByRole("heading")).toHaveText(D);
});
