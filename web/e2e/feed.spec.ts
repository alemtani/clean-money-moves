import { expect, type Page, test } from "@playwright/test";

// M2 visualizations (#57): the grouped transaction feed, its filters and the raw feed. Every
// expected value is worked out by hand from fixtures/scenarios/fixture/v1.json and EXPECTED.md
// (USD per unit: GBP 1.25, EUR 1.1), mostly on E (Fixture School of Motoring) through day 3.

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
  await page.getByRole("button", { name: "Start day 2" }).click();
  await page.getByRole("button", { name: "End day" }).click();
  await expect(page.getByRole("heading", { level: 2 })).toHaveText("Day 3 · Saturday");
}

test("the feed is grouped by day, latest first, one row per counterparty", async ({
  page,
}, info) => {
  await playToDay3(page);
  await tab(page, "Fixture School of Motoring").click();
  await expect(feed(page, "Grouped")).toHaveAttribute("aria-pressed", "true");
  // EXPECTED.md, daily totals for E: day 3 in $62.50 (t25), out $2,200 (t22); t21 is internal.
  await expect(days(page)).toHaveText([
    "Day 3 · Saturdayin US$62.50 · out US$2,200.00",
    "Day 2 · Fridayin US$2,437.50 · out US$0.00",
    "Day 1 · Thursdayin US$1,187.50 · out US$0.00",
  ]);
  // Day 3 in time order: t21 at 09:00, t22 at 09:05, t25 at 12:00. Rhein Fahrzeuge is new today.
  await expect(groups(page)).toHaveCount(8); // 3 on day 3, 3 on day 2, 2 on day 1
  await expect(groups(page).nth(0)).toHaveText(
    "⇄ ownFixture School of Motoring(same account)1£1,800.00≈ US$2,250.00ACH09:00",
  );
  await expect(groups(page).nth(1)).toHaveText(
    // E's card expects £20 out a day: t22 is over it (EXPECTED.md, "Alerts", al_4).
    "out →Rhein Fahrzeuge Test GmbHNewAlert@ Rhine Test Bank1€2,000.00FX≈ US$2,200.00ACH09:05",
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

  // C: day 1 was quiet, and t26 moves money between its own two accounts on day 3.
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
  // Filtered, a day's totals are its rows' (t22 €2,000 = $2,200; t25 no longer counts), and days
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
  await expect(groups(page)).toHaveCount(3); // t25, t14, t04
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
  // t25: every column, as before grouping.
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

// Every grouped row's total, with its USD and FX tag, is in view without scrolling sideways
// (#88). Test Travel's day-1 wire to Outback Tours gets two more payments, in other formats,
// added to the view the server returns, for a row with a long format list.
test("every grouped row's total is in view, without scrolling sideways", async ({ page }, info) => {
  await page.route(/\/api\/v1\/games\/[^/]+(\/actions)?$/, async (route) => {
    const response = await route.fetch();
    const view = await response.json();
    const t02 = view.transactions?.find((t: { id: string }) => t.id === "t02");
    if (t02) {
      view.transactions.push(
        { ...t02, id: "t02b", minute: t02.minute + 1, format: "reinvestment" },
        { ...t02, id: "t02c", minute: t02.minute + 2, format: "credit_card" },
      );
    }
    await route.fulfill({ response, json: view });
  });
  await playToDay3(page);
  const scroller = page.locator(".feed .table-scroll");
  const clients = page.getByRole("tablist", { name: "Clients" }).getByRole("tab");
  const names = await clients.allTextContents();
  for (const name of names) {
    await tab(page, name).click();
    const box = (await scroller.boundingBox())!;
    const width = await scroller.evaluate((e) => e.scrollWidth - e.clientWidth);
    expect(width, `${name}: the table scrolls sideways`).toBe(0);
    for (const amount of await groups(page).locator("td.amount").all()) {
      const cell = (await amount.boundingBox())!;
      const text = await amount.textContent();
      expect(cell.x, `${name}, ${text}`).toBeGreaterThanOrEqual(box.x);
      expect(cell.x + cell.width, `${name}, ${text}`).toBeLessThanOrEqual(box.x + box.width);
    }
  }
  await tab(page, "Test Travel").click();
  const outback = groups(page).filter({ hasText: "Outback Tours Test Pty" }).last(); // day 1
  await expect(outback.locator("td.format")).toHaveText("Wire / Reinvestment / Credit card");
  await page.locator(".feed").screenshot({
    path: `test-results/screenshots/feed-fit-${info.project.name}.png`,
    animations: "disabled",
  });
});

// The raw feed sorts by any column (PRD §3.3); a second tap reverses it. E through day 3: t21
// £1,800 ($2,250, FX CONVERSION), t22 €2,000 ($2,200, VEHICLE PURCHASE), t15 £1,200 ($1,500,
// LESSONS X10), t05 £900 ($1,125, BLOCK BOOKING), t16 £700 ($875, INTENSIVE COURSE), and t25,
// t14, t04 £50 each ($62.50, LESSONBOOK), ties in latest-first order.
test("the raw feed sorts by a column, and back the other way", async ({ page }, info) => {
  await playToDay3(page);
  await tab(page, "Fixture School of Motoring").click();
  await feed(page, "Raw feed").click();
  const references = table(page).locator("tbody td:nth-child(8)");
  // A reference cell also holds the Alert tag of an alerted row (E's card alerts most of them).
  const refs = (...texts: string[]) => texts.map((t) => new RegExp(`^${t}(Alert)?$`));
  const header = (name: string) => table(page).getByRole("columnheader", { name });
  await expect(header("Day")).toHaveAttribute("aria-sort", "descending");

  await header("Paid").getByRole("button").click();
  await expect(header("Paid")).toHaveAttribute("aria-sort", "descending");
  await expect(header("Day")).not.toHaveAttribute("aria-sort");
  await expect(references).toHaveText(
    refs(
      "FX CONVERSION",
      "VEHICLE PURCHASE",
      "LESSONS X10",
      "BLOCK BOOKING",
      "INTENSIVE COURSE",
      "LESSONBOOK",
      "LESSONBOOK",
      "LESSONBOOK",
    ),
  );
  await header("Paid").getByRole("button").click();
  await expect(header("Paid")).toHaveAttribute("aria-sort", "ascending");
  await expect(references.first()).toHaveText(refs("LESSONBOOK")[0]!);
  await expect(references.last()).toHaveText(refs("FX CONVERSION")[0]!);

  await header("Reference").getByRole("button").click();
  await expect(header("Reference")).toHaveAttribute("aria-sort", "ascending");
  await expect(references).toHaveText(
    refs(
      "BLOCK BOOKING",
      "FX CONVERSION",
      "INTENSIVE COURSE",
      "LESSONBOOK",
      "LESSONBOOK",
      "LESSONBOOK",
      "LESSONS X10",
      "VEHICLE PURCHASE",
    ),
  );
  await shot(page, "raw-sorted", info.project.name);
});

// The raw feed fits its panel without scrolling sideways: every amount, paid and received, and
// every sort heading lies inside the scroller's visible box, on a phone and on a desktop.
test("the raw feed fits its panel, sort headings included", async ({ page }, info) => {
  await playToDay3(page);
  await tab(page, "Fixture School of Motoring").click();
  await feed(page, "Raw feed").click();
  const scroller = page.locator(".feed .table-scroll");
  const box = (await scroller.boundingBox())!;
  expect(await scroller.evaluate((e) => e.scrollWidth - e.clientWidth)).toBe(0);
  const inside = async (cells: string) => {
    for (const cell of await table(page).locator(cells).all()) {
      const at = (await cell.boundingBox())!;
      const text = await cell.textContent();
      expect(at.x, text ?? "").toBeGreaterThanOrEqual(box.x);
      expect(at.x + at.width, text ?? "").toBeLessThanOrEqual(box.x + box.width);
    }
  };
  await inside("td.amount:visible");
  await inside("th button.sort");
  // A card shows what was received only when it differs from what was paid: t21's €2,000 for
  // £1,800. The table keeps both columns.
  await expect(table(page).locator("td.received:visible")).toHaveCount(1);
  await expect(table(page).locator("td.received:visible")).toContainText("€2,000.00");
  await table(page).getByRole("columnheader", { name: "Reference" }).getByRole("button").click();
  await expect(table(page).locator("tbody td.reference").first()).toHaveText(/^BLOCK BOOKING/);
  await page.locator(".feed").screenshot({
    path: `test-results/screenshots/feed-raw-fit-${info.project.name}.png`,
    animations: "disabled",
  });
});
