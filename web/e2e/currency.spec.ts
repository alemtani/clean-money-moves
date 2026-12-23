import { expect, type Page, test } from "@playwright/test";

// Currencies (#86): the home currency is named once, amounts not in it are tagged FX, and every
// amount not in USD shows its USD. Expected values are worked out by hand from
// fixtures/scenarios/fixture/v1.json and EXPECTED.md: home currency GBP, USD per unit GBP 1.25 and
// AUD 0.7. On days 1 and 2, D (Test Travel) pays Outback Tours A$1,000 by wire at 08:00 (t02,
// t09) and is paid £500 by card at 17:00 (t06, t17).

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({
    path: `test-results/screenshots/currency-${name}-${project}.png`,
    fullPage: true,
    animations: "disabled",
  });

const rows = (page: Page) => page.getByRole("table", { name: "Transactions" }).locator("tbody tr");
const graph = (page: Page) => page.getByRole("group", { name: /^Counterparty graph of/ });
const card = (page: Page) => page.getByRole("region", { name: "Details" });

async function start(page: Page) {
  await page.goto("/");
  await page.getByRole("button", { name: "Start", exact: true }).click();
}

test("the briefing and the case header name the home currency", async ({ page }, info) => {
  await start(page);
  await expect(page.getByRole("dialog", { name: "Briefing" })).toContainText(
    "Your bank: Fixture Bank (United Kingdom). Its home currency is GBP: an amount in any other is tagged FX.",
  );
  await page.getByRole("button", { name: "Start day 2" }).click();
  await expect(
    page.getByText("Five on Fixture Street · Fixture Bank · home currency GBP"),
  ).toBeVisible();
  await shot(page, "header", info.project.name);
});

test("a foreign amount is tagged FX in the table and the graph's card", async ({
  page,
}, info) => {
  await start(page);
  await page.getByRole("button", { name: "Start day 2" }).click();
  await page.getByRole("tab", { name: "Test Travel", exact: true }).click();

  await page.getByRole("button", { name: "Every payment" }).click();
  // t02 in Australian dollars is foreign; t06 in pounds isn't, and still shows its USD. Day 1's
  // rows come last.
  const amount = (who: string) => rows(page).filter({ hasText: who }).last().locator("td.paid");
  await expect(amount("Outback Tours Test Pty")).toHaveText("A$1,000.00FX≈ US$700.00");
  await expect(amount("Outback Tours Test Pty").locator(".fx")).toBeVisible();
  await expect(amount("Holiday Card Settlements Test")).toHaveText("£500.00≈ US$625.00");
  await shot(page, "table", info.project.name);

  await page.getByRole("button", { name: "Graph of who pays whom" }).click();
  // t02 and t09 on the graph: a repeat, tagged FX, with its USD.
  await graph(page).getByRole("button", { name: "···0005 to Outback Tours Test Pty" }).focus();
  await page.keyboard.press("Enter");
  await expect(card(page).getByRole("paragraph")).toHaveText([
    "···0005 → Outback Tours Test Pty",
    "2× · A$2,000.00 FX",
    "Wire · d1–2 · ≈ US$1,400.00",
    "@ Southern Cross Test Bank",
    "First seen day 1",
    // D's card expects £350 out a day: both payments are over it (EXPECTED.md, "Alerts").
    "In an alert",
  ]);
  await card(page).scrollIntoViewIfNeeded();
  await shot(page, "edge-card", info.project.name);
});
