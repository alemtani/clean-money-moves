import { expect, type Page, test } from "@playwright/test";

// M2 visualizations (#57): the grouped transaction feed, its filters and the raw feed. Every
// expected value is worked out by hand from fixtures/scenarios/fixture/v1.json and EXPECTED.md
// (USD per unit: GBP 1.25, EUR 1.1), mostly on C (Fixture School of Motoring) through day 3.

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({
    path: `test-results/screenshots/feed-${name}-${project}.png`,
    fullPage: true,
    animations: "disabled",
  });

const table = (page: Page) => page.getByRole("table", { name: "Transactions" });
const days = (page: Page) => table(page).locator("tr.day-head");
const groups = (page: Page) => table(page).locator("tr.group");
const tab = (page: Page, name: string) => page.getByRole("tab", { name, exact: true });
const feed = (page: Page, name: string) =>
  page.getByRole("group", { name: "Feed" }).getByRole("button", { name });
const filter = (page: Page, name: string) => page.getByRole("combobox", { name });

async function playToDay3(page: Page) {
  await page.goto("/");
  await page.getByRole("button", { name: "Start", exact: true }).click();
  await page.getByRole("button", { name: "Start day 1" }).click();
  for (const day of ["Day 2 · Friday", "Day 3 · Saturday"]) {
    await page.getByRole("button", { name: "End day" }).click();
    await expect(page.getByRole("heading", { level: 2 })).toHaveText(day);
  }
}

test("the feed is grouped by day, latest first, one row per counterparty", async ({
  page,
}, info) => {
  await playToDay3(page);
  await tab(page, "Fixture School of Motoring").click();
  await expect(feed(page, "Grouped")).toHaveAttribute("aria-pressed", "true");
  // EXPECTED.md, daily totals for C: day 3 in $62.50 (t30), out $2,200 (t27); t26 is internal.
  await expect(days(page)).toHaveText([
    "Day 3 · Saturdayin US$62.50 · out US$2,200.00",
    "Day 2 · Fridayin US$2,437.50 · out US$0.00",
    "Day 1 · Thursdayin US$1,187.50 · out US$0.00",
  ]);
  // Day 3 in time order: t26 at 09:00, t27 at 09:05, t30 at 12:00. Rhein Fahrzeuge is new today.
  await expect(groups(page)).toHaveCount(8); // 3 on day 3, 3 on day 2, 2 on day 1
  await expect(groups(page).nth(0)).toHaveText(
    "⇄ ownFixture School of Motoring(same account)1£1,800.00≈ US$2,250.00ACH09:00",
  );
  await expect(groups(page).nth(1)).toHaveText(
    "out →Rhein Fahrzeuge Test GmbHNew@ Rhine Test Bank1€2,000.00FX≈ US$2,200.00ACH09:05",
  );
  await expect(groups(page).nth(2)).toHaveText(
    "← inLessonBook Test Ltd@ Northgate Test Bank1£50.00≈ US$62.50Credit card12:00",
  );
  // NEW sits on each counterparty's first day: s2 and s3 on day 2, LessonBook and s1 on day 1.
  await expect(groups(page).filter({ hasText: "New" })).toHaveCount(5);
  await expect(groups(page).nth(5)).toContainText("C. MarchettiNew");
  await expect(groups(page).nth(6)).toContainText("LessonBook Test LtdNew");
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBe(0);
  await shot(page, "grouped", info.project.name);

  // D: day 1 was quiet, and t31 moves money between its own two accounts on day 3.
  await tab(page, "Testmoor Athletic FC").click();
  await expect(days(page).nth(2)).toHaveText("Day 1 · Thursdayno transactions");
  await expect(groups(page).nth(0)).toContainText("⇄ ownTestmoor Athletic FC(their other account)");
});

test("filters narrow both feeds, and the raw feed keeps every column", async ({ page }, info) => {
  await playToDay3(page);
  await tab(page, "Fixture School of Motoring").click();

  await filter(page, "Direction").selectOption({ label: "Out" });
  await expect(groups(page)).toHaveCount(1);
  await expect(groups(page)).toContainText("Rhein Fahrzeuge Test GmbH");
  // Filtered, a day's totals are its rows' (t27 €2,000 = $2,200; t30 no longer counts), and days
  // with nothing matching are hidden.
  await expect(days(page)).toHaveText(["Day 3 · Saturdayin US$0.00 · out US$2,200.00"]);
  await shot(page, "filtered-out", info.project.name);

  // A filter that matches nothing leaves no day, and says so.
  await filter(page, "Direction").selectOption({ label: "Own accounts" });
  await filter(page, "Format").selectOption({ label: "Credit card" });
  await expect(days(page)).toHaveCount(0);
  await expect(table(page)).toContainText("No matching transactions");
  await filter(page, "Format").selectOption({ label: "All" });

  await filter(page, "Direction").selectOption({ label: "All" });
  await filter(page, "Counterparty").selectOption({ label: "LessonBook Test Ltd" });
  await expect(groups(page)).toHaveCount(3); // t30, t17, t05
  // £50 = $62.50 in each day, nothing out.
  await expect(days(page)).toHaveText([
    "Day 3 · Saturdayin US$62.50 · out US$0.00",
    "Day 2 · Fridayin US$62.50 · out US$0.00",
    "Day 1 · Thursdayin US$62.50 · out US$0.00",
  ]);
  await shot(page, "filtered", info.project.name);

  await feed(page, "Raw feed").click();
  await expect(feed(page, "Raw feed")).toHaveAttribute("aria-pressed", "true");
  const raw = table(page).locator("tbody tr");
  await expect(raw).toHaveCount(3);
  // t30: every column, as before grouping.
  await expect(raw.first()).toHaveText(
    "312:00LessonBook Test LtdFixture School of Motoring£50.00≈ US$62.50£50.00≈ US$62.50" +
      "Credit cardLESSONBOOK",
  );
  await shot(page, "raw", info.project.name);

  // The choice of feed stays across tabs; the filters start afresh.
  await tab(page, "Test Street Bakery").click();
  await expect(feed(page, "Raw feed")).toHaveAttribute("aria-pressed", "true");
  await expect(filter(page, "Counterparty")).toHaveValue("");
  await expect(raw).toHaveCount(7);
});
