import { expect, type Page, test } from "@playwright/test";
import { decide, endTheDay } from "./decide";

// Alerts, the first rule end to end (#98): rapid movement of funds on the fixture. Every expected
// value is worked out by hand in fixtures/scenarios/fixture/EXPECTED.md, "Alerts": D (Test Travel)
// takes a school trip's £8,000 on days 3 and 4 and pays the tour operator A$12,000 each day, so
// al_1 opens on day 3 (days 2–3: $11,250 in, $9,100 out after the first money in, 81%) and is updated on day 4 (days 3–4:
// $21,250 in, $17,500 out, 82%).

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({
    path: `test-results/screenshots/alerts-${name}-${project}.png`,
    fullPage: true,
    animations: "disabled",
  });

const tab = (page: Page, name: string) => page.getByRole("tab", { name, exact: true });
const alerts = (page: Page) => page.getByRole("region", { name: /^Alerts/ });
const items = (page: Page) => alerts(page).getByRole("listitem", { name: /alert$/ });
const table = (page: Page) => page.getByRole("table", { name: "Transactions" });
const groups = (page: Page) => table(page).locator("tr.group");
const alerted = (page: Page) => table(page).locator("tbody tr.alerted");
const details = (page: Page) =>
  table(page).getByRole("list", { name: "Alerts on this transaction" });
const filter = (page: Page) => page.getByRole("combobox", { name: "Alerts" });
const feed = (page: Page, name: string) =>
  page.getByRole("group", { name: "Feed" }).getByRole("button", { name });
const edges = (page: Page) => page.locator(".graph-scroll g.edge");

const DAY_3 =
  "81% of US$11,250.00 received went out within days 2–3 (rule: 80%, with at least US$10,000.00 in)";
const DAY_4 =
  "82% of US$21,250.00 received went out within days 3–4 (rule: 80%, with at least US$10,000.00 in)";

async function endDay(page: Page, next: string) {
  await page.getByRole("button", { name: "End day" }).click();
  await expect(page.getByRole("heading", { level: 2 })).toHaveText(next);
}

async function start(page: Page) {
  await page.goto("/");
  await page.getByRole("button", { name: "Start", exact: true }).click();
  await page.getByRole("button", { name: "Start day 2" }).click();
  await expect(page.getByRole("heading", { level: 2 })).toHaveText("Day 2 · Friday");
}

test("an alert opens on day 3 with its rationale, and its rows are red", async ({ page }, info) => {
  await start(page);
  await tab(page, "Test Travel").click();
  // Days 1–2 measure only $1,250 in: no alert yet, and no red row.
  await expect(alerts(page)).toContainText("Alerts · none through day 2");
  await expect(alerted(page)).toHaveCount(0);

  await endDay(page, "Day 3 · Saturday");
  await tab(page, "Test Travel").click();
  await expect(items(page)).toHaveCount(1);
  const alert = items(page).first();
  await expect(alert).toContainText("Rapid movement of funds");
  await expect(alert.locator(".alert-mark")).toHaveText("New");
  await expect(alert).toContainText(DAY_3);
  await expect(alert).toContainText("Days 2–3 · opened day 3, 17:00 · 5 transactions");
  // Its transactions, in time order: t17 (day 2), t20, t38, t39, t27. Not t09: it left before
  // any money came in.
  await alert.getByText("Its transactions").click();
  await expect(alert.locator(".alert-txns li")).toHaveText([
    "d2 17:00 · in ← Holiday Card Settlements Test · £500.00",
    "d3 08:00 · out → Outback Tours Test Pty · A$1,000.00",
    "d3 10:00 · in ← Harrowfield Test School · £8,000.00",
    "d3 15:00 · out → Outback Tours Test Pty · A$12,000.00",
    "d3 17:00 · in ← Holiday Card Settlements Test · £500.00",
  ]);

  // Grouped: 7 rows through day 3; day 3's three and day 2's card payment hold an alerted
  // payment, and say so.
  await expect(groups(page)).toHaveCount(7);
  await expect(alerted(page)).toHaveCount(4);
  await expect(alerted(page).getByRole("button", { name: "Alert" })).toHaveCount(4);
  await expect(groups(page).nth(3)).not.toHaveClass(/alerted/); // day 2, t09
  await expect(groups(page).nth(5)).not.toHaveClass(/alerted/); // day 1, t02
  await expect(groups(page).nth(6)).not.toHaveClass(/alerted/); // day 1, t06
  // In the graph, D's three edges carry alerted payments.
  await expect(edges(page)).toHaveCount(3);
  await expect(page.locator(".graph-scroll g.edge.edge-alerted")).toHaveCount(3);
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBe(0);
  await shot(page, "day-3", info.project.name);

  // E has no alert: an alert is a lead the bank raised, not a verdict.
  await tab(page, "Fixture School of Motoring").click();
  await expect(alerts(page)).toContainText("Alerts · none through day 3");
  await expect(alerted(page)).toHaveCount(0);
});

test("the feed filters to alerted rows, and a tap shows a row's alerts", async ({ page }, info) => {
  await start(page);
  await endDay(page, "Day 3 · Saturday");
  await tab(page, "Test Travel").click();

  await filter(page).selectOption({ label: "Alerted only" });
  // t20 and t39 to the tours, t38 from the school, t27 from the card company; on day 2 t17.
  await expect(groups(page)).toHaveCount(4);
  await expect(alerted(page)).toHaveCount(4);
  await expect(groups(page).nth(1)).toContainText("Harrowfield Test School");

  // A tap on the row opens its alerts under it; another closes them.
  await groups(page).nth(1).click();
  await expect(details(page)).toHaveCount(1);
  await expect(details(page)).toHaveText(`Rapid movement of funds · ${DAY_3}`);
  await expect(groups(page).nth(1).getByRole("button", { name: "Alert" })).toHaveAttribute(
    "aria-expanded",
    "true",
  );
  await shot(page, "tapped", info.project.name);
  await groups(page).nth(1).getByRole("button", { name: "Alert" }).click();
  await expect(details(page)).toHaveCount(0);

  // The raw feed: the 5 alerted transactions, each red, each opening its alert.
  await feed(page, "Raw feed").click();
  const raw = table(page).locator("tbody tr");
  await expect(raw).toHaveCount(5);
  await expect(alerted(page)).toHaveCount(5);
  await raw.filter({ hasText: "GROUP YR9 DEPOSIT" }).click();
  await expect(details(page)).toHaveText(`Rapid movement of funds · ${DAY_3}`);
  await shot(page, "raw", info.project.name);

  await filter(page).selectOption({ label: "All" });
  // 8 rows through day 3, t39's alert still open under it.
  await expect(table(page).locator("tbody tr:not(.alert-detail)")).toHaveCount(8);
  await expect(details(page)).toHaveCount(1);
});

test("on day 4 the alert is updated, and the window shows it as it stood", async ({
  page,
}, info) => {
  await start(page);
  await endDay(page, "Day 3 · Saturday");
  await endDay(page, "Day 4 · Sunday");
  await tab(page, "Test Travel").click();
  const alert = items(page).first();
  await expect(alert.locator(".alert-mark")).toHaveText("Updated");
  await expect(alert).toContainText(DAY_4);
  await expect(alert).toContainText("Days 2–4 · updated day 4, 17:00 · 9 transactions");
  await shot(page, "day-4", info.project.name);

  // Back to day 3: the alert as it stood then, new, with its first update only.
  await page.getByRole("slider").fill("3");
  await expect(alert.locator(".alert-mark")).toHaveText("New");
  await expect(alert).toContainText(DAY_3);
  await expect(alert).toContainText("Days 2–3 · opened day 3, 17:00 · 5 transactions");
  // Back to day 2: it hadn't opened.
  await page.getByRole("slider").fill("2");
  await expect(alerts(page)).toContainText("Alerts · none through day 2");
  await expect(alerted(page)).toHaveCount(0);
});

test("a client cleared by a wrong SAR takes its alerts with it", async ({ page }) => {
  await start(page);
  await decide(page, "Test Travel", "SAR", "Money in, straight out.");
  await endTheDay(page);
  // The SAR ends day 2; on day 3 D is cleared, so the alert it would have opened isn't shown.
  await expect(page.getByRole("heading", { level: 2 })).toHaveText("Day 3 · Saturday");
  await expect(tab(page, "Test Travel")).toHaveCount(0);
  for (const name of ["Test Street Bakery", "Fixture School of Motoring"]) {
    await tab(page, name).click();
    await expect(alerts(page)).toContainText("Alerts · none through day 3");
    await expect(alerted(page)).toHaveCount(0);
  }
});
