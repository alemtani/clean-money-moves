import { expect, type Page, test } from "@playwright/test";

// Clarity fixes from the M1 playtest, one test each. Expected values are worked out by hand
// from fixtures/scenarios/fixture/v1.json and EXPECTED.md (USD per unit: GBP 1.25, EUR 1.1).

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({ path: `test-results/screenshots/${name}-${project}.png`, fullPage: true });

const rows = (page: Page) => page.getByRole("table", { name: "Transactions" }).locator("tbody tr");
const tab = (page: Page, name: string) => page.getByRole("tab", { name, exact: true });
const day = (page: Page) => page.getByRole("heading", { level: 2 });

async function startTheCase(page: Page) {
  await page.goto("/");
  await page.getByRole("button", { name: "Start" }).click();
  await expect(page.getByRole("heading", { name: "Six on Fixture Street" })).toBeVisible();
}

async function playDay1(page: Page) {
  await startTheCase(page);
  await page.getByRole("button", { name: "Start day 1" }).click();
  // The raw feed: one row per transaction.
  await page.getByRole("button", { name: "Raw feed" }).click();
  await expect(day(page)).toHaveText("Day 1 · Thursday");
}

async function endDay(page: Page, nextDay: string) {
  await page.getByRole("button", { name: "End day" }).click();
  await expect(day(page)).toHaveText(nextDay);
}

test("P1.1: the case list and the briefing name your bank and its country", async ({
  page,
}, info) => {
  await page.goto("/");
  await expect(page.getByRole("listitem")).toContainText(
    "Six on Fixture Street · Your bank: Fixture Bank (United Kingdom)",
  );
  await shot(page, "p1-1-case-list-bank", info.project.name);
  await startTheCase(page);
  await expect(page.getByText("Your bank: Fixture Bank (United Kingdom)")).toBeVisible();
  await shot(page, "p1-1-briefing-bank", info.project.name);
});

test("P1.2: amounts show their USD equivalent, except amounts in USD", async ({ page }, info) => {
  await playDay1(page);
  // t01: £1,000 = $1,250.
  await expect(rows(page).first().locator("td.amount")).toHaveText([
    "£1,000.00≈ US$1,250.00",
    "£1,000.00≈ US$1,250.00",
  ]);
  await shot(page, "p1-2-usd", info.project.name);
});

test("P1.3: transactions that stay with the client are noted", async ({ page }, info) => {
  await playDay1(page);
  await endDay(page, "Day 2 · Friday");
  await endDay(page, "Day 3 · Saturday");

  await tab(page, "Fixture School of Motoring").click();
  // t26: C converts £1,800 ($2,250) into €2,000 ($2,200) within its one account.
  await expect(rows(page).filter({ hasText: "FX CONVERSION" })).toHaveText(
    "309:00Fixture School of MotoringFixture School of Motoring(same account)" +
      "£1,800.00≈ US$2,250.00€2,000.00FX≈ US$2,200.00ACHFX CONVERSION",
  );
  await shot(page, "p1-3-same-account", info.project.name);

  await tab(page, "Testmoor Athletic FC").click();
  // t31: D moves £1,000 between its two accounts.
  await expect(rows(page).filter({ hasText: "GROUND FUND" })).toContainText(
    "312:00Testmoor Athletic FCTestmoor Athletic FC(their other account)",
  );
  await shot(page, "p1-3-other-account", info.project.name);
});

test("P1.4: a cold reopen comes back to the same screen and tab", async ({ page }, info) => {
  await playDay1(page);
  await endDay(page, "Day 2 · Friday");
  await tab(page, "Test Travel").click();
  await expect(tab(page, "Test Travel")).toHaveAttribute("aria-selected", "true");
  await expect(page).toHaveURL(/#\/games\/[^/]+\/clients\/E$/);

  // No hash, as when the app is opened afresh.
  await page.goto("/");
  await expect(day(page)).toHaveText("Day 2 · Friday");
  await expect(tab(page, "Test Travel")).toHaveAttribute("aria-selected", "true");
  await expect(page).toHaveURL(/#\/games\/[^/]+\/clients\/E$/);
  await shot(page, "p1-4-cold-reopen", info.project.name);

  // An explicit case list stays the case list, and is what the next cold open restores.
  await page.getByRole("link", { name: "Your cases" }).click();
  await expect(page.getByRole("button", { name: "Resume" })).toBeVisible();
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Resume" })).toBeVisible();
});

test("P1.5: Back from the day view goes to the case list", async ({ page }, info) => {
  await playDay1(page);
  await endDay(page, "Day 2 · Friday");
  await tab(page, "Test Travel").click();
  await page.goBack();
  await expect(page.getByRole("heading", { name: "Your cases" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Resume" })).toBeVisible();
  await shot(page, "p1-5-back-to-cases", info.project.name);
});

test("P1.6: a game that's gone goes to the case list and says so", async ({ page }, info) => {
  await playDay1(page);
  const gameUrl = page.url();
  // Discard it from the case list in another tab (dev mode).
  const other = await page.context().newPage();
  await other.goto("/#/");
  await other.getByRole("button", { name: "Discard game" }).click();
  await other.getByRole("button", { name: "Confirm discard" }).click();
  await expect(other.getByRole("button", { name: "Start" })).toBeVisible();

  // An action on it.
  await page.getByRole("button", { name: "End day" }).click();
  await expect(page.getByRole("heading", { name: "Your cases" })).toBeVisible();
  await expect(page.getByRole("alert")).toHaveText("This game no longer exists.");
  await shot(page, "p1-6-gone-on-action", info.project.name);

  // A load of it.
  await other.goto(gameUrl);
  await expect(other.getByRole("alert")).toHaveText("This game no longer exists.");
  await expect(other).toHaveURL(/#\/$/);

  // The notice goes with the next move.
  await page.getByRole("button", { name: "Start" }).click();
  await expect(page.getByRole("heading", { name: "Six on Fixture Street" })).toBeVisible();
  await page.goBack();
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("P1.7: the debrief URL of a game still playing opens the game", async ({ page }, info) => {
  await playDay1(page);
  await endDay(page, "Day 2 · Friday");
  const game = page.url();
  await page.goto(`${game}/debrief`);
  await expect(day(page)).toHaveText("Day 2 · Friday");
  await expect(page).toHaveURL(game);
  await shot(page, "p1-7-debrief-while-playing", info.project.name);
});
