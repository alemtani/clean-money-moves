import type { Page } from "@playwright/test";
import { expect, test } from "./player";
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
const rows = (page: Page) => table(page).locator("tbody tr:not(.alert-detail)");
const open = (page: Page, section: string) => page.getByRole("button", { name: section }).click();
const alerted = (page: Page) => table(page).locator("tbody tr.alerted");
const details = (page: Page) =>
  table(page).getByRole("list", { name: "Alerts on this transaction" });
const filter = (page: Page) => page.getByRole("combobox", { name: "Alerts" });
const edges = (page: Page) => page.locator(".graph-scroll g.edge");
const redEdges = (page: Page) => page.locator(".graph-scroll g.edge.edge-alerted");
const redParties = (page: Page) => page.locator(".parties .party.alerted");

const DAY_3 =
  "81% of £9k received went out within days 2–3 (rule: 80%, with at least £8k in)";
const PROFILE_DAY_2 =
  "£560 out on day 2, against the card's £350 a day (rule: over 150%)";
const CHANGE_DAY_3 =
  "£15.8k in and out on day 3, 14.9× the £1.06k daily average before it (rule: 3.0×, at least £8k)";
const ROUND_DAY_3 = "5 payments in exact multiples of 1,000 on days 1–3 (rule: 3)";
const DAY_4 =
  "82% of £17k received went out within days 3–4 (rule: 80%, with at least £8k in)";

// The short lines: the same measurements, to three figures, without the rule.
const SHORT_RAPID_DAY_3 = "£9k came in, £7.28k went straight out";
const SHORT_PROFILE_DAY_3 = "£8.5k in, £500 expected; £7.28k out, £350 expected";
const SHORT_CHANGE_DAY_3 = "£15.8k moved, 15× its usual day";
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
  await expect(alert.locator("summary strong")).toHaveText("£560 out, £350 expected");
  // The exact numbers, the rule and the transactions are a tap away.
  await expect(alert.getByText(PROFILE_DAY_2)).toBeHidden();
  await alert.locator("summary").first().click();
  await expect(alert.getByText(PROFILE_DAY_2)).toBeVisible();
  await expect(alert).toContainText("Day 2 · updated day 2, 08:00 · 1 transaction");
  // The card's alert is about the client's whole day, so it turns nothing red.
  await open(page, "Every payment");
  await expect(rows(page)).toHaveCount(4);
  await expect(alerted(page)).toHaveCount(0);
  await expect(redParties(page)).toHaveCount(0);
  await expect(redEdges(page)).toHaveCount(0);
  await shot(page, "day-2", info.project.name);

  // C: four sponsors' £500 on day 2, $2,500 against $375 a day.
  await tab(page, "Testmoor Athletic FC").click();
  const club = items(page).first();
  await expect(club.locator(".alert-mark")).toHaveText("New");
  await expect(club).toContainText(
    "£2k in on day 2, against the card's £300 a day (rule: over 150%)",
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
  // Rapid movement counted t17 (day 2), t20, t38, t39 and t27, but not t09: it left before any
  // money came in. The school first paid on day 3, so it's new; the others are from day 1. Most
  // money first: A$13,000 at £0.56, then the card company's two £500.
  await rapid.locator("summary").first().click();
  await expect(rapid.getByRole("heading", { level: 5 })).toHaveText([
    "1 first seen today · £8k in",
    "2 seen before that · £1k in, £7.28k out",
  ]);
  const counted = rapid.locator(".party");
  await expect(counted.locator(".who")).toHaveText([
    /^Harrowfield Test School\s*New$/,
    "Outback Tours Test Pty",
    "Holiday Card Settlements Test",
  ]);
  // The new name carries the tag for its payment; the others' payments of the day carry their own.
  await expect(counted.nth(0).locator(".payments .new")).toHaveCount(0);
  await expect(counted.locator(".payments li").filter({ hasText: "New" })).toHaveText([
    /^d3 15:00.*New/,
    /^d3 08:00.*New/,
    /^d3 17:00.*New/,
  ]);
  await expect(counted.locator(".amount")).toHaveText(["£8k in", "£7.28k out", "£1k in"]);
  // An alert covers several days, so each row says the day, never a time, even for today's.
  await expect(counted.locator(".when")).toHaveText(["day 3", "day 3", "day 3"]);
  await expect(counted.nth(1)).toContainText("2 payments");
  await expect(counted.nth(2)).toContainText("2 payments, 1 today");
  // It measures the whole day, so it singles out nobody; round amounts singles out both of its.
  await expect(rapid.locator(".party.alerted")).toHaveCount(0);
  await expect(items(page).nth(3).locator(".party.alerted")).toHaveCount(2);
  await counted.nth(1).locator("summary").click();
  await expect(counted.nth(1).locator(".payments li")).toHaveCount(2);

  // 8 payments through day 3. Red are the five in round thousands: t02, t09, t20, t38, t39. The
  // other three alerts measure the client's whole day, so they single out none.
  await open(page, "Every payment");
  await expect(rows(page)).toHaveCount(8);
  await expect(alerted(page)).toHaveCount(5);
  await expect(alerted(page).getByRole("button", { name: "Alert" })).toHaveCount(5);
  await expect(rows(page).last()).not.toHaveClass(/alerted/); // day 1, t06
  // So are the tour operator and the school, in the list and the graph, but not the card company.
  await expect(redParties(page)).toHaveCount(2);
  await expect(redParties(page).nth(0)).toContainText("Outback Tours Test Pty");
  await expect(redParties(page).nth(0)).toContainText("4 payments, 2 today · Round amounts");
  await expect(redParties(page).nth(1)).toContainText("Harrowfield Test School");
  await redParties(page).nth(0).locator("summary").click();
  await expect(redParties(page).nth(0).locator(".payments li.alerted")).toHaveCount(4);
  await expect(edges(page)).toHaveCount(3);
  await expect(redEdges(page)).toHaveCount(2);
  await edges(page)
    .and(page.getByRole("button", { name: /Harrowfield Test School/ }))
    .focus();
  await page.keyboard.press("Enter");
  await expect(page.getByText("Alert: Round amounts")).toBeVisible();
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBe(0);
  await shot(page, "day-3", info.project.name);
});

test("the feed filters to alerted rows, and a tap on a red one shows why it's red", async ({
  page,
}, info) => {
  await start(page);
  await endDay(page, "Day 3 · Saturday");
  await tab(page, "Test Travel").click();

  await open(page, "Every payment");
  await filter(page).selectOption({ label: "Alerted only" });
  // Every payment in an alert, red or not: all but t06.
  await expect(rows(page)).toHaveCount(7);
  await expect(alerted(page)).toHaveCount(5);
  await expect(rows(page).nth(1)).toContainText("Harrowfield Test School");

  // A tap on the school's row opens the alert that singles it out; another closes it.
  await rows(page).nth(1).click();
  await expect(details(page)).toHaveCount(1);
  await expect(details(page).getByRole("listitem")).toHaveText([
    `Round amounts · ${SHORT_ROUND_DAY_3}`,
  ]);
  await expect(rows(page).nth(1).getByRole("button", { name: "Alert" })).toHaveAttribute(
    "aria-expanded",
    "true",
  );
  await shot(page, "tapped", info.project.name);
  await rows(page).nth(1).getByRole("button", { name: "Alert" }).click();
  await expect(details(page)).toHaveCount(0);

  // The card company's payment (t27) is in alerts but not red, so a tap opens nothing.
  await rows(page).nth(3).click();
  await expect(details(page)).toHaveCount(0);
  await rows(page).filter({ hasText: "GROUP YR9 DEPOSIT" }).click();
  await expect(details(page)).toHaveCount(1);
  await shot(page, "raw", info.project.name);

  await filter(page).selectOption({ label: "All" });
  // 8 rows through day 3, t38's alerts still open under it.
  await expect(rows(page)).toHaveCount(8);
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
  // It measures days 3 and 4 now, so t17 (day 2) and t20 (before the first money in) are gone.
  await expect(rapid).toContainText("Days 3–4 · updated day 4, 17:00 · 7 transactions");
  // The school was new yesterday, so its name isn't tagged; each payment of day 4 is.
  await expect(rapid.locator("h5")).toHaveText([
    "1 first seen in the days before · £16k in",
    "2 seen before that · £1k in, £14k out",
  ]);
  await expect(rapid.locator(".party .who .new")).toHaveCount(0);
  await expect(rapid.locator(".payments li")).toHaveCount(7);
  await expect(rapid.locator(".payments li .new")).toHaveCount(4);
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
  await page.getByRole("button", { name: "Day 3", exact: true }).click();
  await expect(rapid.locator(".alert-mark")).toHaveText("New");
  await expect(rapid).toContainText(DAY_3);
  await expect(rapid).toContainText("Days 2–3 · opened day 3, 17:00 · 5 transactions");
  await expect(rapid.locator(".party .who .new")).toHaveCount(1);
  await expect(redParties(page)).toHaveCount(2);
  // Back to day 2: only the profile alert had opened.
  await page.getByRole("button", { name: "Day 2", exact: true }).click();
  await expect(alerts(page)).toContainText("Alerts on day 2 · 1");
  await expect(rapid).toHaveCount(0);
  await expect(items(page).first()).toContainText(PROFILE_DAY_2);
});

test("a client cleared by a wrong SAR takes its alerts with it", async ({ page }) => {
  await start(page);
  await decide(page, "Test Travel", "Report", "Money in, straight out.");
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
