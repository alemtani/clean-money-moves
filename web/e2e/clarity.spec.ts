import type { Page } from "@playwright/test";
import { expect, test } from "./player";
import { A, B, client, D, E, heading, keepTheRest, openAt, openTheGame, startDay } from "./turns";
import { signInAs, tester } from "./accounts";

// Clarity fixes from the M1 playtest, one test each. Expected values are worked out by hand
// from fixtures/scenarios/fixture/v1.json and EXPECTED.md (USD per unit: GBP 1.25, EUR 1.1).

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({ path: `test-results/screenshots/${name}-${project}.png`, fullPage: true });

const rows = (page: Page) => page.getByRole("table", { name: "Transactions" }).locator("tbody tr");
test("P1.1: the case list names your bank and its country", async ({
  page,
}, info) => {
  await page.goto("/");
  await expect(page.getByRole("listitem")).toContainText(
    "Five on Fixture Street · Your bank: Fixture Bank (United Kingdom)",
  );
  await shot(page, "p1-1-case-list-bank", info.project.name);
});

test("P1.2: an amount in the home currency stands alone", async ({ page }, info) => {
  await openAt(page, 2, "Test Street Bakery");
  await page.getByRole("button", { name: "Every payment" }).click();
  // t08, the latest: £1,000.
  await expect(rows(page).first().locator("td.amount")).toHaveText([
    "£1,000.00",
    "£1,000.00",
  ]);
  await shot(page, "p1-2-home", info.project.name);
});

test("P1.3: transactions that stay with the client are noted", async ({ page }, info) => {
  await openAt(page, 3, E);
  await page.getByRole("button", { name: "Every payment" }).click();
  // t21: E converts £1,800 into €2,000 (£1,760) within its one account.
  await expect(rows(page).filter({ hasText: "FX CONVERSION" })).toHaveText(
    "309:00Fixture School of MotoringFixture School of Motoring(same account)" +
      "£1,800.00€2,000.00FX≈ £1,760.00ACHFX CONVERSION",
  );
  await shot(page, "p1-3-same-account", info.project.name);
});

test("P1.4: a cold reopen comes back to the same screen", async ({ page }) => {
  await openAt(page, 1, D);

  // No hash, as when the app is opened afresh.
  await page.goto("/");
  await expect(client(page).getByRole("heading")).toHaveText(D);
  await expect(page).toHaveURL(/#\/games\/[^/]+$/);

  // An explicit case list stays the case list, and is what the next cold open restores.
  await page.getByRole("link", { name: "Your cases" }).click();
  await expect(page.getByRole("button", { name: "Resume" })).toBeVisible();
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Resume" })).toBeVisible();
});

test("P1.5: Back from a client goes to the case list", async ({ page }) => {
  await openAt(page, 1, D);
  await page.goBack();
  await expect(page.getByRole("heading", { name: "Your cases" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Resume" })).toBeVisible();
});

test("P1.6: a game that's gone goes to the case list and says so", async ({ page }, info) => {
  await signInAs(page.context(), tester("gone", info));
  await openTheGame(page);
  const gameUrl = page.url();
  // Start it over from the case list in another tab.
  const other = await page.context().newPage();
  await other.goto("/#/");
  await other.getByRole("button", { name: "Start over" }).click();
  await other.getByRole("button", { name: "Delete and start over" }).click();
  await expect(other.getByRole("dialog", { name: "Briefing" })).toBeVisible();

  // A day on it.
  await startDay(page, 1);
  await keepTheRest(page, [A, D, B, E]);
  await expect(page.getByRole("heading", { name: "Your cases" })).toBeVisible();
  await expect(page.getByRole("alert")).toHaveText("This game no longer exists.");
  await shot(page, "p1-6-gone-on-action", info.project.name);

  // A load of it.
  await other.goto(gameUrl);
  await expect(other.getByRole("alert")).toHaveText("This game no longer exists.");
  await expect(other).toHaveURL(/#\/$/);

  // The notice goes with the next move.
  await page.getByRole("button", { name: "Resume" }).click();
  await expect(heading(page)).toHaveText("Day 1 · Thursday");
  await page.goBack();
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("P1.7: the debrief URL of a game still playing opens the game", async ({ page }, info) => {
  await openTheGame(page);
  const game = page.url();
  await page.goto(`${game}/debrief`);
  await expect(heading(page)).toHaveText("Day 1 · Thursday");
  await expect(page).toHaveURL(game);
  await shot(page, "p1-7-debrief-while-playing", info.project.name);
});
