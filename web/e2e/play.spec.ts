import { expect, type Page, test } from "@playwright/test";

// C2: playing the fixture with End day alone, and resuming after a reload. Expected values are
// from fixtures/scenarios/fixture/EXPECTED.md ("Released transactions") and v1.json. The day view
// opens at the end of day 2 on the first client's tab, Test Street Bakery (A): t01 and t07 on
// day 1, t08 and t18 on day 2, then t19, t24 and t28 on day 3, and t31 and t35 on day 4.

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({ path: `test-results/screenshots/${name}-${project}.png`, fullPage: true });

// t01: 06:00 on day 1, Test Street Bakery pays Morning Flour Co £1,000 in cash.
const t01 = [
  "1",
  "06:00",
  "Test Street Bakery",
  "Morning Flour Co",
  "£1,000.00≈ US$1,250.00", // with its USD equivalent, at the fixture's $1.25 per pound
  "£1,000.00≈ US$1,250.00",
  "Cash",
  "BREAD ORDER",
  "Alert", // over A's card of £600 out a day (EXPECTED.md, "Alerts")
].join("");

const rows = (page: Page) => page.getByRole("table", { name: "Transactions" }).locator("tbody tr");

async function startTheCase(page: Page) {
  await page.goto("/");
  await expect(page.getByRole("listitem")).toHaveCount(1);
  await expect(page.getByRole("listitem")).toContainText(
    "Five on Fixture Street · Your bank: Fixture Bank (United Kingdom)",
  );
  await page.getByRole("button", { name: "Start" }).click();
  await expect(page.getByRole("heading", { name: "Five on Fixture Street" })).toBeVisible();
  await expect(page.getByText("Word is that one of your five clients")).toBeVisible();
}

async function endDay(page: Page, nextDay: string) {
  await page.getByRole("button", { name: "End day" }).click();
  await expect(page.getByRole("heading", { level: 2 })).toHaveText(nextDay);
}

test("plays the fixture to money_gone with End day alone", async ({ page }, testInfo) => {
  const project = testInfo.project.name;
  await startTheCase(page);
  await shot(page, "briefing", project);
  await page.getByRole("button", { name: "Start day 2" }).click();
  // Every payment: one row per transaction.
  await page.getByRole("button", { name: "Every payment" }).click();

  // The game opens on day 2, with days 1 and 2 in the feed.
  await expect(page.getByRole("heading", { level: 2 })).toHaveText("Day 2 · Friday");
  await expect(page.getByText("2 reports left")).toBeVisible();
  await expect(rows(page)).toHaveCount(4);
  // Latest day first, in time order within a day: day 2's t08 and t18, then day 1's t01 and t07.
  await expect(rows(page).first()).toContainText("206:00Test Street Bakery"); // t08
  await expect(rows(page).nth(1)).toContainText("218:00Card Takings LtdTest Street Bakery"); // t18
  await expect(rows(page).nth(2)).toHaveText(t01);
  // The table scrolls sideways in its own box; the page never does, phone included.
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBe(0);
  await shot(page, "day-2", project);

  await endDay(page, "Day 3 · Saturday");
  await expect(rows(page)).toHaveCount(7);
  await endDay(page, "Day 4 · Sunday");
  await expect(rows(page)).toHaveCount(9);

  await page.getByRole("button", { name: "End day" }).click();
  await expect(page.getByRole("heading", { name: "Done a runner. [leak:verdict-money-gone]" }))
    .toBeVisible();
  await expect(page.getByRole("button", { name: "End day" })).toHaveCount(0);
  // The verdict screen replaces the day view (C3).
  await expect(rows(page)).toHaveCount(0);
  await shot(page, "money-gone", project);

  await page.getByRole("link", { name: "See the debrief" }).click();
  await expect(page.getByText("The money's gone · ended on day 4")).toBeVisible();
  await expect(page.getByText("The launderer was Fixture School of Motoring.")).toBeVisible();
  await expect(page.getByText("You filed no SARs.")).toBeVisible();

  // An ended case offers its debrief on the case list, not Resume.
  await page.getByRole("link", { name: "Your cases" }).click();
  await expect(page.getByRole("button", { name: "See debrief" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Resume" })).toHaveCount(0);
  await shot(page, "case-list-ended", project);
  await page.getByRole("button", { name: "See debrief" }).click();
  await expect(page.getByText("The money's gone · ended on day 4")).toBeVisible();
});

test("resumes the game after a reload", async ({ page }, testInfo) => {
  await startTheCase(page);
  await page.getByRole("button", { name: "Start day 2" }).click();
  // Every payment: one row per transaction.
  await page.getByRole("button", { name: "Every payment" }).click();
  await endDay(page, "Day 3 · Saturday");

  await page.reload();
  await page.getByRole("button", { name: "Every payment" }).click();
  await expect(page.getByRole("heading", { level: 2 })).toHaveText("Day 3 · Saturday");
  await expect(rows(page)).toHaveCount(7);

  await page.getByRole("link", { name: "Your cases" }).click();
  await expect(page.getByRole("button", { name: "Resume" })).toBeVisible();
  await shot(page, "case-list-resume", testInfo.project.name);
  await page.getByRole("button", { name: "Resume" }).click();
  await expect(page.getByRole("heading", { level: 2 })).toHaveText("Day 3 · Saturday");
});

test("Try again resubmits the same End day after the connection drops", async ({ page }) => {
  await startTheCase(page);
  await page.getByRole("button", { name: "Start day 2" }).click();
  // Every payment: one row per transaction.
  await page.getByRole("button", { name: "Every payment" }).click();
  await expect(rows(page)).toHaveCount(4);

  // Every attempt fails in the network (the client's own retries included) until we let one
  // through. Each carries the same Idempotency-Key: it's one intent.
  const keys: string[] = [];
  let online = false;
  await page.route("**/api/v1/games/*/actions", (route) => {
    keys.push(route.request().headers()["idempotency-key"] ?? "");
    return online ? route.continue() : route.abort("internetdisconnected");
  });

  await page.getByRole("button", { name: "End day" }).click();
  const tryAgain = page.getByRole("button", { name: "Try again" });
  await expect(tryAgain).toBeVisible({ timeout: 10_000 });
  await expect(page.getByRole("heading", { level: 2 })).toHaveText("Day 2 · Friday");

  online = true;
  await tryAgain.click();
  await expect(page.getByRole("heading", { level: 2 })).toHaveText("Day 3 · Saturday");
  await expect(rows(page)).toHaveCount(7);
  await expect(tryAgain).toHaveCount(0);
  expect(keys).toHaveLength(4); // three attempts, then the Try again
  expect(new Set(keys).size).toBe(1);
});
