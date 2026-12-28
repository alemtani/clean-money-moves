import type { Page } from "@playwright/test";
import { expect, test } from "./player";

// C2b: a tab per client, opening on the first. Every expected value is worked out by hand from
// fixtures/scenarios/fixture/v1.json (clients, accounts, transactions) and EXPECTED.md.

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({ path: `test-results/screenshots/${name}-${project}.png`, fullPage: true });

const rows = (page: Page) => page.getByRole("table", { name: "Transactions" }).locator("tbody tr");
const tab = (page: Page, name: string) => page.getByRole("tab", { name, exact: true });
const card = (page: Page) => page.getByRole("region", { name: "Client" });

// Tab, then its row counts through day 2, where the game opens, and through day 3. t24 (B pays
// A) is on both A's and B's tabs; t21 (E to E) and t26 (C to C) are listed once.
const counts: [string, number, number][] = [
  ["Test Street Bakery", 4, 7], // t01 t07 t08 t18 | t19 t24 t28
  ["Robin Testwell", 1, 3], // t03 | t23 t24
  ["Testmoor Athletic FC", 4, 5], // t10–t13 | t26
  ["Test Travel", 4, 8], // t02 t06 t09 t17 | t20 t38 t39 t27
  ["Fixture School of Motoring", 5, 8], // t04 t05 t14 t15 t16 | t21 t22 t25
];

async function openTheGame(page: Page) {
  await page.goto("/");
  await page.getByRole("button", { name: "Start" }).click();
  await page.getByRole("button", { name: "Start day 2" }).click();
  // Every payment: one row per transaction.
  await page.getByRole("button", { name: "Every payment" }).click();
  await expect(page.getByRole("heading", { level: 2 })).toHaveText("Day 2 · Friday");
}

async function endDay(page: Page, nextDay: string) {
  await page.getByRole("button", { name: "End day" }).click();
  await expect(page.getByRole("heading", { level: 2 })).toHaveText(nextDay);
}

test("each tab narrows the table to its client, on day 2 and day 3", async ({ page }, info) => {
  await openTheGame(page);
  await expect(page.getByRole("tab")).toHaveText(counts.map(([name]) => name));
  await expect(tab(page, "Test Street Bakery")).toHaveAttribute("aria-selected", "true");
  await expect(card(page)).toContainText("Test Street Bakery");
  for (const [name, day2] of counts) {
    await tab(page, name).click();
    await expect(tab(page, name)).toHaveAttribute("aria-selected", "true");
    await expect(rows(page)).toHaveCount(day2);
  }

  await endDay(page, "Day 3 · Saturday");
  // The open tab stays open across End day.
  await expect(tab(page, "Fixture School of Motoring")).toHaveAttribute("aria-selected", "true");
  for (const [name, , day3] of counts) {
    await tab(page, name).click();
    await expect(rows(page)).toHaveCount(day3);
  }

  await tab(page, "Robin Testwell").click();
  // B's three rows, latest day first: t23, t24 on day 3, then t03 on day 1.
  await expect(rows(page).nth(0)).toContainText("310:00Robin TestwellLettings Test Ltd");
  await expect(rows(page).nth(1)).toContainText("311:30Robin TestwellTest Street Bakery");
  await expect(rows(page).nth(2)).toContainText("109:00Testco PayrollRobin Testwell"); // t03
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBe(0);
  await shot(page, "tab-robin-testwell", info.project.name);
  await tab(page, "Testmoor Athletic FC").click();
  await shot(page, "tab-testmoor-athletic", info.project.name);
});

const kyc = (page: Page) => card(page).getByRole("definition");
const expected = (page: Page) => card(page).getByText("Expected activity", { exact: true });

test("the game opens on day 2 and each client's tab shows its KYC card", async ({ page }, info) => {
  await openTheGame(page);
  // Days 1 and 2 are both in the feed: t01 on day 1 and t08 on day 2, latest first.
  await expect(rows(page).first()).toContainText("206:00Test Street Bakery"); // t08
  await expect(rows(page).last()).toContainText("118:00Card Takings Ltd"); // t07

  // EXPECTED.md, "Client cards": kind, category and accounts, then the expected activity a day,
  // folded until tapped and open from then on, across tabs.
  await expect(card(page)).toContainText("Business · bakery · 1 account");
  await expect(kyc(page).first()).toBeHidden();
  await shot(page, "kyc-folded", info.project.name);
  await expected(page).click();
  await expect(kyc(page)).toHaveText([
    "£100.00",
    "£600.00",
    "Cash, Credit card",
    "A flour mill, and card takings from the till.",
    "Sales of bread and cakes.",
  ], { useInnerText: true });
  await shot(page, "kyc-test-street-bakery", info.project.name);

  await tab(page, "Fixture School of Motoring").click();
  await expect(card(page)).toContainText("Fixture School of Motoring");
  await expect(card(page)).toContainText("Business · driving instructor · 1 account");
  await expect(card(page)).toContainText("A self-employed driving instructor.");
  await expect(kyc(page)).toHaveText([
    "£50.00",
    "£20.00",
    "Credit card, ACH",
    "A lesson booking platform, and pupils paying for lessons.",
    "Lesson fees.",
  ], { useInnerText: true });
  await expect(card(page)).toContainText("Pupils say the instructor will knock a bit off for cash.");
  // No account numbers: the table names accounts by holder, so a number here would match nothing.
  await expect(card(page)).not.toContainText("10-00-01 41000006");
  await shot(page, "kyc-fixture-school", info.project.name);

  // B is an individual with no category.
  await tab(page, "Robin Testwell").click();
  await expect(card(page)).toContainText("Individual · 1 account");
  await expect(card(page)).toContainText("A personal current account.");
  await expect(kyc(page)).toHaveText([
    "£70.00",
    "£50.00",
    "ACH, Credit card",
    "An employer, a landlord and local shops.",
    "A monthly salary.",
  ], { useInnerText: true });
  await expect(card(page)).toContainText(
    "Neighbours say Robin was seen leaving a card game with a thick envelope.",
  );

  // C has two accounts.
  await tab(page, "Testmoor Athletic FC").click();
  await expect(card(page)).toContainText("Business · football club · 2 accounts");
  await expect(kyc(page)).toHaveText([
    "£300.00",
    "£150.00",
    "ACH",
    "Local businesses that sponsor the club or rent its boxes.",
    "Sponsorship, box renewals and gate money.",
  ], { useInnerText: true });
  await expect(card(page)).toContainText(
    "Fans whisper that the chairman's loans to the club never get paid back.",
  );

  await tab(page, "Test Travel").click();
  await expect(card(page)).toContainText("Business · travel agent · 1 account");
  await expect(kyc(page)).toHaveText([
    "£500.00",
    "£350.00",
    "Wire, Credit card",
    "Tour operators in Australia, a card settlement company, and schools booking group trips.",
    "Holiday bookings paid by card, and school trips paid by bank transfer.",
  ], { useInnerText: true });
  await expect(card(page)).toContainText("Word is the owner spends more time in Australia");
  await shot(page, "kyc-test-travel", info.project.name);
});
