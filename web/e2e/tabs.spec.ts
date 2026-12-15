import { expect, type Page, test } from "@playwright/test";

// C2b: a tab per client, opening on the first. Every expected value is worked out by hand from
// fixtures/scenarios/fixture/v1.json (clients, accounts, transactions) and EXPECTED.md.

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({ path: `test-results/screenshots/${name}-${project}.png`, fullPage: true });

const rows = (page: Page) => page.getByRole("table", { name: "Transactions" }).locator("tbody tr");
const tab = (page: Page, name: string) => page.getByRole("tab", { name, exact: true });
const card = (page: Page) => page.getByRole("region", { name: "Client" });

// Tab, then its row counts through day 1 and through day 3. t29 (B pays A) is on both A's and
// B's tabs; t26 (C to C) and t31 (D to D) are listed once.
const counts: [string, number, number][] = [
  ["Test Street Bakery", 2, 7], // t01 t08 | t10 t21 t23 t29 t33
  ["Robin Testwell", 1, 3], // t04 | t28 t29
  ["Fixture School of Motoring", 2, 8], // t05 t06 | t17 t18 t19 t26 t27 t30
  ["Testmoor Athletic FC", 0, 5], // none | t13–t16 t31
  ["Test Travel", 2, 6], // t03 t07 | t12 t20 t25 t32
  ["Test Stores", 2, 6], // t02 t09 | t11 t22 t24 t34
];

async function playDay1(page: Page) {
  await page.goto("/");
  await page.getByRole("button", { name: "Start" }).click();
  await page.getByRole("button", { name: "Start day 1" }).click();
  // The raw feed: one row per transaction.
  await page.getByRole("button", { name: "Raw feed" }).click();
  await expect(page.getByRole("heading", { level: 2 })).toHaveText("Day 1 · Thursday");
}

async function endDay(page: Page, nextDay: string) {
  await page.getByRole("button", { name: "End day" }).click();
  await expect(page.getByRole("heading", { level: 2 })).toHaveText(nextDay);
}

test("each tab narrows the table to its client, on day 1 and day 3", async ({ page }, info) => {
  await playDay1(page);
  await expect(page.getByRole("tab")).toHaveText(counts.map(([name]) => name));
  await expect(tab(page, "Test Street Bakery")).toHaveAttribute("aria-selected", "true");
  await expect(card(page)).toContainText("Test Street Bakery");
  for (const [name, day1] of counts) {
    await tab(page, name).click();
    await expect(tab(page, name)).toHaveAttribute("aria-selected", "true");
    await expect(rows(page)).toHaveCount(day1);
  }

  await endDay(page, "Day 2 · Friday");
  await endDay(page, "Day 3 · Saturday");
  // The open tab stays open across End day.
  await expect(tab(page, "Test Stores")).toHaveAttribute("aria-selected", "true");
  for (const [name, , day3] of counts) {
    await tab(page, name).click();
    await expect(rows(page)).toHaveCount(day3);
  }

  await tab(page, "Robin Testwell").click();
  // B's three rows, latest day first: t28, t29 on day 3, then t04 on day 1.
  await expect(rows(page).nth(0)).toContainText("310:00Robin TestwellLettings Test Ltd");
  await expect(rows(page).nth(1)).toContainText("311:30Robin TestwellTest Street Bakery");
  await expect(rows(page).nth(2)).toContainText("109:00Testco PayrollRobin Testwell"); // t04
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBe(0);
  await shot(page, "tab-robin-testwell", info.project.name);
  await tab(page, "Testmoor Athletic FC").click();
  await shot(page, "tab-testmoor-athletic", info.project.name);
});

test("each client's tab shows its card", async ({ page }, info) => {
  await playDay1(page);

  await tab(page, "Fixture School of Motoring").click();
  await expect(card(page)).toContainText("Fixture School of Motoring");
  await expect(card(page)).toContainText("Business · driving instructor");
  await expect(card(page)).toContainText("A self-employed driving instructor.");
  await expect(card(page)).toContainText("Pupils say the instructor will knock a bit off for cash.");
  // No account numbers: the table names accounts by holder, so a number here would match nothing.
  await expect(card(page)).not.toContainText("10-00-01 41000003");
  await shot(page, "tab-fixture-school", info.project.name);

  // B is an individual with no category.
  await tab(page, "Robin Testwell").click();
  await expect(card(page)).toContainText("Individual");
  await expect(card(page)).not.toContainText("Individual ·");
  await expect(card(page)).toContainText("A personal current account.");
  await expect(card(page)).toContainText(
    "Neighbours say Robin was seen leaving a card game with a thick envelope.",
  );

  await tab(page, "Testmoor Athletic FC").click();
  await expect(card(page)).toContainText("Business · football club");
  await expect(card(page)).toContainText(
    "Fans whisper that the chairman's loans to the club never get paid back.",
  );
});
