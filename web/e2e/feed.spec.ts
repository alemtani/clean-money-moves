import { expect, type Page, test } from "@playwright/test";

// Who a client dealt with, a row per counterparty, and every payment with its filters. Every
// expected value is worked out by hand from fixtures/scenarios/fixture/v1.json and EXPECTED.md
// (USD per unit: GBP 1.25, EUR 1.1), mostly on E (Fixture School of Motoring) through day 3.

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({
    path: `test-results/screenshots/feed-${name}-${project}.png`,
    fullPage: true,
    animations: "disabled",
  });

const table = (page: Page) => page.getByRole("table", { name: "Transactions" });
const tab = (page: Page, name: string) => page.getByRole("tab", { name, exact: true });
const open = (page: Page, section: string) => page.getByRole("button", { name: section }).click();
const filter = (page: Page, name: string) => page.getByRole("combobox", { name });
const parties = (page: Page) => page.getByRole("region", { name: /^Who moved money/ });
// The rows on show: the ones folded under "quiet" are hidden until it's opened.
const party = (page: Page) => parties(page).locator(".party:visible");

async function playToDay3(page: Page) {
  await page.goto("/");
  await page.getByRole("button", { name: "Start", exact: true }).click();
  await page.getByRole("button", { name: "Start day 2" }).click();
  await page.getByRole("button", { name: "End day" }).click();
  await expect(page.getByRole("heading", { level: 2 })).toHaveText("Day 3 · Saturday");
}

test("a client's day is a row per counterparty, the latest first", async ({ page }, info) => {
  await playToDay3(page);
  await tab(page, "Fixture School of Motoring").click();
  // EXPECTED.md, daily totals for E: day 3 in $62.50 (t25), out $2,200 (t22); t21 is internal.
  await expect(parties(page)).toContainText("Who moved money today");
  await expect(parties(page)).toContainText("US$63 in, US$2.2k out.");
  // t25 at 12:00, t22 at 09:05, t21 at 09:00. LessonBook's £50 came on each of the three days.
  await expect(party(page).locator("summary")).toHaveText([
    "←LessonBook Test Ltd£150 in3 payments, 1 today12:00",
    "→Rhein Fahrzeuge Test GmbHNew€2k out1 payment09:05",
    "⇄Own accounts£1.8k1 payment09:00",
  ]);
  await shot(page, "parties", info.project.name);

  // Quiet today: s3 and s2, last seen on day 2 at 16:10 and earlier, then s1 on day 1.
  await parties(page).getByText("3 quiet today").click();
  await expect(party(page)).toHaveCount(6);
  await expect(party(page).nth(3)).toContainText("C. Marchetti");
  await expect(party(page).nth(3)).toContainText("day 2");
  await expect(party(page).nth(5)).toContainText("day 1");

  // A tap opens every payment, exactly, latest first.
  await party(page).nth(0).locator("summary").click();
  await expect(party(page).nth(0)).toContainText("Banks with Northgate Test Bank");
  await expect(party(page).nth(0).locator(".payments li")).toHaveText([
    "d3 12:00LESSONBOOK · Credit card£50.00 in",
    /^d2 .*£50\.00 in$/,
    /^d1 .*£50\.00 in$/,
  ]);
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBe(0);
  await shot(page, "parties-open", info.project.name);
});

test("looking back a day shows who was new then", async ({ page }, info) => {
  await playToDay3(page);
  await tab(page, "Fixture School of Motoring").click();
  await page.getByRole("button", { name: "Day 2", exact: true }).click();
  // Day 2: LessonBook again, and s2 and s3 for the first time (EXPECTED.md, first appearances).
  await expect(parties(page)).toContainText("Who moved money on day 2");
  await expect(party(page)).toHaveCount(3);
  await expect(party(page).locator(".new")).toHaveCount(2);
  await expect(party(page).filter({ hasText: "LessonBook" })).toContainText(
    "2 payments, 1 that day",
  );
  await shot(page, "parties-day-2", info.project.name);

  // C had no payments on day 1.
  await tab(page, "Testmoor Athletic FC").click();
  await page.getByRole("button", { name: "Day 1", exact: true }).click();
  await expect(parties(page)).toContainText("Nobody. No payments.");
});

// Test Travel's day gets ten more senders, added to the view the server returns: past eight
// rows the rest wait behind a button.
test("a busy day folds past eight rows", async ({ page }) => {
  await page.route(/\/api\/v1\/games\/[^/]+(\/actions)?$/, async (route) => {
    const response = await route.fetch();
    const view = await response.json();
    const t27 = view.transactions?.find((t: { id: string }) => t.id === "t27");
    for (let i = 0; t27 && i < 10; i++) {
      view.transactions.push({ ...t27, id: `more${i}`, from: `acc_more${i}`, minute: 1100 + i });
    }
    await route.fulfill({ response, json: view });
  });
  await playToDay3(page);
  await tab(page, "Test Travel").click();
  // D's own day 3: the tour operator, the school and the card company, with the ten.
  await expect(party(page)).toHaveCount(8);
  await parties(page).getByRole("button", { name: "5 more today" }).click();
  await expect(party(page)).toHaveCount(13);
});

test("filters narrow every payment, which keeps every column", async ({ page }, info) => {
  await playToDay3(page);
  await tab(page, "Fixture School of Motoring").click();
  await open(page, "Every payment");
  const raw = table(page).locator("tbody tr");
  await expect(raw).toHaveCount(8);

  await filter(page, "Direction").selectOption({ label: "Out" });
  await expect(raw).toHaveCount(1);
  await expect(raw).toContainText("Rhein Fahrzeuge Test GmbH");

  await filter(page, "Direction").selectOption({ label: "Own accounts" });
  await filter(page, "Format").selectOption({ label: "Credit card" });
  await expect(raw).toHaveCount(0);
  await expect(page.getByText("No matching payments")).toBeVisible();
  await filter(page, "Format").selectOption({ label: "All" });

  await filter(page, "Direction").selectOption({ label: "All" });
  await filter(page, "Counterparty").selectOption({ label: "LessonBook Test Ltd" });
  await expect(raw).toHaveCount(3); // t25, t14, t04
  await expect(raw.first()).toHaveText(
    "312:00LessonBook Test LtdFixture School of Motoring£50.00≈ US$62.50£50.00≈ US$62.50" +
      "Credit cardLESSONBOOK",
  );
  await shot(page, "raw", info.project.name);

  // The section stays open across tabs; the filters start afresh.
  await tab(page, "Test Street Bakery").click();
  await expect(filter(page, "Counterparty")).toHaveValue("");
  await expect(raw).toHaveCount(7);
});

// The raw feed sorts by any column (PRD §3.3); a second tap reverses it. E through day 3: t21
// £1,800 ($2,250, FX CONVERSION), t22 €2,000 ($2,200, VEHICLE PURCHASE), t15 £1,200 ($1,500,
// LESSONS X10), t05 £900 ($1,125, BLOCK BOOKING), t16 £700 ($875, INTENSIVE COURSE), and t25,
// t14, t04 £50 each ($62.50, LESSONBOOK), ties in latest-first order.
test("the raw feed sorts by a column, and back the other way", async ({ page }, info) => {
  await playToDay3(page);
  await tab(page, "Fixture School of Motoring").click();
  await open(page, "Every payment");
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
  await open(page, "Every payment");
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
