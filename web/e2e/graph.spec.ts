import { expect, type Page, test } from "@playwright/test";

// M2 visualizations (#57): the per-client counterparty graph and its details card. Every expected
// value is worked out by hand from fixtures/scenarios/fixture/v1.json and EXPECTED.md, on
// C (Fixture School of Motoring): LessonBook pays £50 by card every day, A. Pennyworth pays on
// day 1 only, B. Okonkwo-Hale and C. Marchetti first pay on day 2, and on day 3 C pays €2,000 to
// Rhein Fahrzeuge (t27) and moves money between its own accounts (t26, not drawn).

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({
    path: `test-results/screenshots/graph-${name}-${project}.png`,
    fullPage: true,
    animations: "disabled",
  });

const graph = (page: Page) => page.getByRole("group", { name: /^Counterparty graph of/ });
const box = (page: Page, name: string) => graph(page).getByRole("img", { name });
const edge = (page: Page, name: string) => graph(page).getByRole("button", { name });
const card = (page: Page) => page.getByRole("region", { name: "Details" });

async function openC(page: Page) {
  await page.goto("/");
  await page.getByRole("button", { name: "Start", exact: true }).click();
  await page.getByRole("button", { name: "Start day 1" }).click();
  await page.getByRole("tab", { name: "Fixture School of Motoring", exact: true }).click();
}

async function endDay(page: Page, nextDay: string) {
  await page.getByRole("button", { name: "End day" }).click();
  await expect(page.getByRole("heading", { level: 2 })).toHaveText(nextDay);
}

test("the graph marks first appearances and mutes counterparties not active today", async ({
  page,
}) => {
  await openC(page);
  await expect(graph(page)).toHaveAccessibleName(
    "Counterparty graph of Fixture School of Motoring through day 1",
  );
  // Day 1: both senders are new, as everything is on day 1.
  await expect(box(page, "LessonBook Test Ltd, @ Northgate Test Bank, NEW")).toBeVisible();
  await expect(box(page, "A. Pennyworth, @ Kestrel Test Bank, NEW")).toBeVisible();

  await endDay(page, "Day 2 · Friday");
  await expect(box(page, "LessonBook Test Ltd, @ Northgate Test Bank")).toHaveAccessibleName(
    "LessonBook Test Ltd, @ Northgate Test Bank",
  );
  await expect(box(page, "A. Pennyworth, @ Kestrel Test Bank, muted")).toBeVisible();
  await expect(box(page, "B. Okonkwo-Hale, @ Northgate Test Bank, NEW")).toBeVisible();
  await expect(box(page, "C. Marchetti, @ Wealdstone Test Bank, NEW")).toBeVisible();
  // Four senders into C's one account; no recipients yet. Only the four edges are buttons.
  await expect(graph(page).getByRole("button")).toHaveCount(4);
  await expect(box(page, "A. Pennyworth, @ Kestrel Test Bank, muted")).not.toHaveAttribute(
    "tabindex",
  );
});

test("selecting an edge shows its details under the graph", async ({ page }, info) => {
  await openC(page);
  await endDay(page, "Day 2 · Friday");
  await expect(card(page)).toHaveText("Tap a line for its details.");

  // t06: Pennyworth's one payment, on day 1, when it was first seen (EXPECTED.md).
  await edge(page, "A. Pennyworth to ···0003").focus();
  await page.keyboard.press("Enter");
  await expect(card(page)).toContainText("Selected edge");
  await expect(card(page).getByRole("paragraph")).toHaveText([
    "A. Pennyworth → ···0003",
    "£900.00 · ACH",
    "d1 14:00",
    "@ Kestrel Test Bank",
    "First seen day 1",
  ]);
  // Selecting it again clears the card.
  await page.keyboard.press("Enter");
  await expect(card(page)).toHaveText("Tap a line for its details.");

  // t05 and t17: £50 by card on days 1 and 2. From the keyboard, as edges overlap at their ends.
  await graph(page).getByRole("button", { name: "LessonBook Test Ltd to ···0003" }).focus();
  await page.keyboard.press("Enter");
  await expect(card(page).getByRole("paragraph")).toHaveText([
    "LessonBook Test Ltd → ···0003",
    "2× · £100.00",
    "Credit card · d1–2",
    "@ Northgate Test Bank",
    "First seen day 1",
  ]);

  // Day 3: €2,000 out to a new recipient, with its USD equivalent; t26 adds no edge.
  await endDay(page, "Day 3 · Saturday");
  await expect(graph(page).getByRole("button")).toHaveCount(5);
  await graph(page).getByRole("button", { name: "···0003 to Rhein Fahrzeuge Test GmbH" }).focus();
  await page.keyboard.press("Enter");
  await expect(card(page).getByRole("paragraph")).toHaveText([
    "···0003 → Rhein Fahrzeuge Test GmbH",
    "€2,000.00 · ACH",
    "d3 09:05 · US$2,200.00",
    "@ Rhine Test Bank",
    "First seen today",
  ]);
  // Labels sit on the edges on a desktop; on a phone they're only in the card.
  const label = graph(page).locator(".edge-label text", { hasText: "€2,000.00 · ACH" });
  await expect(label).toHaveCount(info.project.name === "phone" ? 0 : 1);
  await shot(page, "day3", info.project.name);
});

test("the day window moves the graph back, with day N's marks", async ({ page }) => {
  await openC(page);
  await endDay(page, "Day 2 · Friday");
  await endDay(page, "Day 3 · Saturday");
  await expect(box(page, "Rhein Fahrzeuge Test GmbH, @ Rhine Test Bank, NEW")).toBeVisible();

  // Through day 2: no t27, so no recipient; Okonkwo-Hale and Marchetti are new again (t18, t19).
  await page.getByRole("slider", { name: "Through day" }).fill("2");
  await expect(graph(page)).toHaveAccessibleName(
    "Counterparty graph of Fixture School of Motoring through day 2",
  );
  await expect(box(page, "Rhein Fahrzeuge Test GmbH")).toHaveCount(0);
  await expect(box(page, "B. Okonkwo-Hale, @ Northgate Test Bank, NEW")).toBeVisible();
  await expect(graph(page).getByRole("button")).toHaveCount(4);
});

test("the graph scrolls sideways in its panel, and an edge takes a tap beside its line", async ({
  page,
}, info) => {
  const phone = info.project.name === "phone";
  await openC(page);
  await endDay(page, "Day 2 · Friday");
  await endDay(page, "Day 3 · Saturday");
  const scroller = page.locator(".graph-scroll");
  const overflow = () =>
    scroller.evaluate((el) => ({
      panel: el.scrollWidth > el.clientWidth,
      page: document.documentElement.scrollWidth > window.innerWidth,
    }));
  // On a phone the graph is wider than the screen: its panel scrolls, the page doesn't.
  expect(await overflow()).toEqual({ panel: phone, page: false });
  await shot(page, "day3-start", info.project.name);

  // t27 runs level from C's one account to its one recipient, at the far right. Scroll to it,
  // then tap 10px under the line.
  const line = edge(page, "···0003 to Rhein Fahrzeuge Test GmbH").locator("path").first();
  await line.scrollIntoViewIfNeeded();
  const at = (await line.boundingBox())!;
  const [x, y] = [at.x + at.width / 2, at.y + at.height / 2 + 10];
  if (phone) await page.touchscreen.tap(x, y);
  else await page.mouse.click(x, y);
  await expect(card(page).getByRole("paragraph").first()).toHaveText(
    "···0003 → Rhein Fahrzeuge Test GmbH",
  );
  if (phone) expect(await scroller.evaluate((el) => el.scrollLeft)).toBeGreaterThan(0);
  await shot(page, "edge-tapped", info.project.name);
});
