import { expect, type Page, test } from "@playwright/test";
import { decide, endTheDay } from "./decide";

// Alerts end to end, rulebook 2's eight rules on the fixture. Every expected value is worked out by
// hand in fixtures/scenarios/fixture/EXPECTED.md, "Alerts". Each client's card raises its first
// alert by day 2. D (Test Travel) expects £350 out a day ($437.50) and pays the tour operator
// A$1,000 ($700) daily, so al_2 opens on day 1. On days 3 and 4 it takes a school trip's £8,000 and
// pays A$12,000 on: rapid movement al_9 (days 2–3: $11,250 in, $9,100 out after the first money in,
// 81%; days 3–4: $21,250 in, $17,500 out, 82%), change from previous activity al_10 and round
// amounts al_8 open on day 3.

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
const PROFILE_DAY_2 =
  "US$700.00 out on day 2, against the card's US$437.50 a day (rule: over 150%)";
const CHANGE_DAY_3 =
  "US$19,725.00 in and out on day 3, 14.9× the US$1,325.00 daily average before it (rule: 3.0×, at least US$10,000.00)";
const ROUND_DAY_3 = "5 payments in exact multiples of 1,000 on days 1–3 (rule: 3)";
const DAY_4 =
  "82% of US$21,250.00 received went out within days 3–4 (rule: 80%, with at least US$10,000.00 in)";

// The short lines: the same measurements, to three figures, without the rule.
const SHORT_RAPID_DAY_3 = "US$11.3k came in, US$9.1k went straight out";
const SHORT_PROFILE_DAY_3 = "US$10.6k in, US$625 expected; US$9.1k out, US$438 expected";
const SHORT_CHANGE_DAY_3 = "US$19.7k moved, 15× its usual day";
const SHORT_ROUND_DAY_3 = "5 payments in round thousands";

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

test("on day 2 every client's card has raised an alert", async ({ page }, info) => {
  await start(page);
  await tab(page, "Test Travel").click();
  // al_2: D's A$1,000 out on days 1 and 2, each over 150% of its card ($656.25).
  await expect(alerts(page)).toContainText("Alerts today · 1");
  const alert = items(page).first();
  await expect(alert).toContainText("Activity above expected profile");
  await expect(alert.locator(".alert-mark")).toHaveText("Updated");
  await expect(alert.locator("summary strong")).toHaveText("US$700 out, US$438 expected");
  // The exact numbers, the rule and the transactions are a tap away.
  await expect(alert.getByText(PROFILE_DAY_2)).toBeHidden();
  await alert.locator("summary").click();
  await expect(alert.getByText(PROFILE_DAY_2)).toBeVisible();
  await expect(alert).toContainText("Days 1–2 · updated day 2, 08:00 · 2 transactions");
  // Grouped: 4 rows, the tour operator's on each day alerted, the card company's not.
  await expect(groups(page)).toHaveCount(4);
  await expect(alerted(page)).toHaveCount(2);
  await expect(alerted(page).nth(0)).toContainText("Outback Tours Test Pty");
  await shot(page, "day-2", info.project.name);

  // C: four sponsors' £500 on day 2, $2,500 against $375 a day.
  await tab(page, "Testmoor Athletic FC").click();
  const club = items(page).first();
  await expect(club.locator(".alert-mark")).toHaveText("New");
  await expect(club).toContainText(
    "US$2,500.00 in on day 2, against the card's US$375.00 a day (rule: over 150%)",
  );
  await expect(club).toContainText("Day 2 · opened day 2, 11:00 · 4 transactions");
  for (const name of ["Test Street Bakery", "Robin Testwell", "Fixture School of Motoring"]) {
    await tab(page, name).click();
    await expect(alerts(page)).toContainText("Alerts today · ");
  }
});

test("on day 3 new alerts open with their rationales, most recently updated first", async ({
  page,
}, info) => {
  await start(page);
  await endDay(page, "Day 3 · Saturday");
  await tab(page, "Test Travel").click();
  // All at 17:00 but round amounts (15:00): rapid movement, profile, change, in rulebook order.
  await expect(items(page)).toHaveCount(4);
  await expect(items(page).locator(".alert-rule")).toHaveText([
    "Rapid movement of funds",
    "Activity above expected profile",
    "Change from previous activity",
    "Round amounts",
  ]);
  await expect(items(page).locator("summary strong")).toHaveText([
    SHORT_RAPID_DAY_3,
    SHORT_PROFILE_DAY_3,
    SHORT_CHANGE_DAY_3,
    SHORT_ROUND_DAY_3,
  ]);
  await expect(items(page).locator(".alert-mark")).toHaveText(["New", "Updated", "New", "New"]);
  const rapid = items(page).nth(0);
  await expect(rapid).toContainText(DAY_3);
  await expect(rapid).toContainText("Days 2–3 · opened day 3, 17:00 · 5 transactions");
  await expect(items(page).nth(2)).toContainText(CHANGE_DAY_3);
  await expect(items(page).nth(2)).toContainText("Day 3 · opened day 3, 17:00 · 4 transactions");
  await expect(items(page).nth(3)).toContainText(ROUND_DAY_3);
  await expect(items(page).nth(3)).toContainText("Days 1–3 · opened day 3, 15:00 · 5 transactions");
  // Rapid movement's transactions, in time order: t17 (day 2), t20, t38, t39, t27. Not t09: it
  // left before any money came in.
  await rapid.locator("summary").click();
  await expect(rapid.locator(".alert-txns li")).toHaveText([
    "d2 17:00 · in ← Holiday Card Settlements Test · £500.00",
    "d3 08:00 · out → Outback Tours Test Pty · A$1,000.00",
    "d3 10:00 · in ← Harrowfield Test School · £8,000.00",
    "d3 15:00 · out → Outback Tours Test Pty · A$12,000.00",
    "d3 17:00 · in ← Holiday Card Settlements Test · £500.00",
  ]);

  // Grouped: 7 rows through day 3. Every one holds an alerted payment but day 1's card
  // payment (t06), which no rule counts.
  await expect(groups(page)).toHaveCount(7);
  await expect(alerted(page)).toHaveCount(6);
  await expect(alerted(page).getByRole("button", { name: "Alert" })).toHaveCount(6);
  await expect(groups(page).nth(6)).not.toHaveClass(/alerted/); // day 1, t06
  // In the graph, D's three edges carry alerted payments.
  await expect(edges(page)).toHaveCount(3);
  await expect(page.locator(".graph-scroll g.edge.edge-alerted")).toHaveCount(3);
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBe(0);
  await shot(page, "day-3", info.project.name);
});

test("the feed filters to alerted rows, and a tap shows a row's alerts", async ({ page }, info) => {
  await start(page);
  await endDay(page, "Day 3 · Saturday");
  await tab(page, "Test Travel").click();

  await filter(page).selectOption({ label: "Alerted only" });
  await expect(groups(page)).toHaveCount(6);
  await expect(alerted(page)).toHaveCount(6);
  await expect(groups(page).nth(1)).toContainText("Harrowfield Test School");

  // A tap on the school's row opens its four alerts under it; another closes them.
  await groups(page).nth(1).click();
  await expect(details(page)).toHaveCount(1);
  await expect(details(page).getByRole("listitem")).toHaveText([
    `Rapid movement of funds · ${SHORT_RAPID_DAY_3}`,
    `Activity above expected profile · ${SHORT_PROFILE_DAY_3}`,
    `Change from previous activity · ${SHORT_CHANGE_DAY_3}`,
    `Round amounts · ${SHORT_ROUND_DAY_3}`,
  ]);
  await expect(groups(page).nth(1).getByRole("button", { name: "Alert" })).toHaveAttribute(
    "aria-expanded",
    "true",
  );
  await shot(page, "tapped", info.project.name);
  await groups(page).nth(1).getByRole("button", { name: "Alert" }).click();
  await expect(details(page)).toHaveCount(0);

  // The raw feed: the 7 alerted transactions, each red, each opening its alerts.
  await feed(page, "Raw feed").click();
  const raw = table(page).locator("tbody tr");
  await expect(raw).toHaveCount(7);
  await expect(alerted(page)).toHaveCount(7);
  await raw.filter({ hasText: "GROUP YR9 DEPOSIT" }).click();
  await expect(details(page).getByRole("listitem").first()).toHaveText(
    `Rapid movement of funds · ${SHORT_RAPID_DAY_3}`,
  );
  await shot(page, "raw", info.project.name);

  await filter(page).selectOption({ label: "All" });
  // 8 rows through day 3, t38's alerts still open under it.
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
  const rapid = items(page).filter({ hasText: "Rapid movement of funds" });
  await expect(rapid.locator(".alert-mark")).toHaveText("Updated");
  await expect(rapid).toContainText(DAY_4);
  await expect(rapid).toContainText("Days 2–4 · updated day 4, 17:00 · 9 transactions");
  // al_2, al_8 and al_9 are updated on day 4; al_10 stays as it was on day 3, folded away.
  await expect(alerts(page)).toContainText("Alerts today · 3");
  const change = items(page).filter({ hasText: "Change from previous activity" });
  await expect(change).toBeHidden();
  await alerts(page).getByText("1 from earlier days").click();
  await expect(change.locator("summary strong")).toHaveText(SHORT_CHANGE_DAY_3);
  await expect(change.locator(".alert-day")).toHaveText("Day 3");
  await expect(change.locator(".alert-mark")).toHaveCount(0);
  await shot(page, "day-4", info.project.name);

  // Back to day 3: the alert as it stood then, new, with its first update only.
  await page.getByRole("slider").fill("3");
  await expect(rapid.locator(".alert-mark")).toHaveText("New");
  await expect(rapid).toContainText(DAY_3);
  await expect(rapid).toContainText("Days 2–3 · opened day 3, 17:00 · 5 transactions");
  // Back to day 2: only the profile alert had opened.
  await page.getByRole("slider").fill("2");
  await expect(alerts(page)).toContainText("Alerts on day 2 · 1");
  await expect(rapid).toHaveCount(0);
  await expect(items(page).first()).toContainText(PROFILE_DAY_2);
});

test("a client cleared by a wrong SAR takes its alerts with it", async ({ page }) => {
  await start(page);
  await decide(page, "Test Travel", "SAR", "Money in, straight out.");
  await endTheDay(page);
  // The SAR ends day 2; on day 3 D is cleared, and with it its four alerts.
  await expect(page.getByRole("heading", { level: 2 })).toHaveText("Day 3 · Saturday");
  await expect(tab(page, "Test Travel")).toHaveCount(0);
  // A: its card's alert, and round amounts on day 3 (£1,000 on each of days 1–3).
  await tab(page, "Test Street Bakery").click();
  await expect(items(page).locator(".alert-rule")).toHaveText([
    "Activity above expected profile",
    "Round amounts",
  ]);
});
