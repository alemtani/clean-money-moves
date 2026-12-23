import { expect, type Locator, type Page, test } from "@playwright/test";
import { expectBadgesClear, expectLabelsClear } from "./labels";

// M2 visualizations (#57): the per-client counterparty graph and its details card. Every expected
// value is worked out by hand from fixtures/scenarios/fixture/v1.json and EXPECTED.md, on
// E (Fixture School of Motoring): LessonBook pays £50 by card every day, A. Pennyworth pays on
// day 1 only, B. Okonkwo-Hale and C. Marchetti first pay on day 2, and on day 3 E pays €2,000 to
// Rhein Fahrzeuge (t22) and converts money within its own account (t21, not drawn). The game
// opens on day 2.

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

async function openE(page: Page) {
  await page.goto("/");
  await page.getByRole("button", { name: "Start", exact: true }).click();
  await page.getByRole("button", { name: "Start day 2" }).click();
  await page.getByRole("tab", { name: "Fixture School of Motoring", exact: true }).click();
  await page.getByRole("button", { name: "Graph of who pays whom" }).click();
}

/** On a phone the graph opens with `box` centred in its scrolling panel, which can still scroll
 * both ways. */
async function expectCentred(page: Page, box: Locator) {
  const scroller = page.locator(".graph-scroll");
  await expect(box).toBeVisible();
  const panel = (await scroller.boundingBox())!;
  const at = (await box.boundingBox())!;
  expect(Math.abs(at.x + at.width / 2 - (panel.x + panel.width / 2))).toBeLessThan(3);
  const { left, max } = await scroller.evaluate((el) => ({
    left: el.scrollLeft,
    max: el.scrollWidth - el.clientWidth,
  }));
  expect(left).toBeGreaterThan(0);
  expect(left).toBeLessThan(max);
}

async function endDay(page: Page, nextDay: string) {
  await page.getByRole("button", { name: "End day" }).click();
  await expect(page.getByRole("heading", { level: 2 })).toHaveText(nextDay);
}

test("the graph marks first appearances and mutes counterparties not active today", async ({
  page,
}, info) => {
  await openE(page);
  await expect(graph(page)).toHaveAccessibleName(
    "Counterparty graph of Fixture School of Motoring through day 2",
  );
  await expect(box(page, "LessonBook Test Ltd, @ Northgate Test Bank")).toHaveAccessibleName(
    "LessonBook Test Ltd, @ Northgate Test Bank",
  );
  await expect(box(page, "A. Pennyworth, @ Kestrel Test Bank, muted")).toBeVisible();
  await expect(box(page, "B. Okonkwo-Hale, @ Northgate Test Bank, NEW")).toBeVisible();
  await expect(box(page, "C. Marchetti, @ Wealdstone Test Bank, NEW")).toBeVisible();
  // Four senders into E's one account; no recipients yet. Only the four edges are buttons.
  await expect(graph(page).getByRole("button")).toHaveCount(4);
  await expect(box(page, "A. Pennyworth, @ Kestrel Test Bank, muted")).not.toHaveAttribute(
    "tabindex",
  );
  // A muted edge's label dims its text, not its plate, so other lines don't show through it.
  // Pennyworth's t05 is in E's profile alert, so its label is alerted as well as muted.
  const muted = graph(page).locator(".edge-label.edge-muted, .edge-label.edge-alerted-muted");
  if (info.project.name === "desktop") {
    await expect(muted).toHaveCount(1);
    await expect(muted).toHaveCSS("opacity", "1");
    await expect(muted.locator("text").first()).toHaveCSS("opacity", "0.38");
  }
  await expectBadgesClear(page);

  // Day 1, through the day window: both senders are new, as everything is on day 1.
  await page.getByRole("button", { name: "Day 1", exact: true }).click();
  await expect(graph(page)).toHaveAccessibleName(
    "Counterparty graph of Fixture School of Motoring through day 1",
  );
  await expect(box(page, "LessonBook Test Ltd, @ Northgate Test Bank, NEW")).toBeVisible();
  await expect(box(page, "A. Pennyworth, @ Kestrel Test Bank, NEW")).toBeVisible();
  await expectBadgesClear(page);
});

test("selecting an edge shows its details under the graph", async ({ page }, info) => {
  await openE(page);
  await expect(card(page)).toHaveText("Tap a line for its details.");

  // t05: Pennyworth's one payment, on day 1, when it was first seen (EXPECTED.md).
  await edge(page, "A. Pennyworth to ···0006").focus();
  await page.keyboard.press("Enter");
  await expect(card(page)).toContainText("Selected edge");
  await expect(card(page).getByRole("paragraph")).toHaveText([
    "A. Pennyworth → ···0006",
    "£900.00 · ACH",
    "d1 14:00 · ≈ US$1,125.00",
    "@ Kestrel Test Bank",
    "First seen day 1",
    "In an alert",
  ]);
  // Selecting it again clears the card.
  await page.keyboard.press("Enter");
  await expect(card(page)).toHaveText("Tap a line for its details.");

  // t04 and t14: £50 by card on days 1 and 2. From the keyboard, as edges overlap at their ends.
  await graph(page).getByRole("button", { name: "LessonBook Test Ltd to ···0006" }).focus();
  await page.keyboard.press("Enter");
  await expect(card(page).getByRole("paragraph")).toHaveText([
    "LessonBook Test Ltd → ···0006",
    "2× · £100.00",
    "Credit card · d1–2 · ≈ US$125.00",
    "@ Northgate Test Bank",
    "First seen day 1",
    "In an alert",
  ]);

  // Day 3: €2,000 out to a new recipient, tagged FX (not GBP), with its USD; t21 adds no edge.
  await endDay(page, "Day 3 · Saturday");
  await expect(graph(page).getByRole("button")).toHaveCount(5);
  await graph(page).getByRole("button", { name: "···0006 to Rhein Fahrzeuge Test GmbH" }).focus();
  await page.keyboard.press("Enter");
  await expect(card(page).getByRole("paragraph")).toHaveText([
    "···0006 → Rhein Fahrzeuge Test GmbH",
    "€2,000.00 FX · ACH",
    "d3 09:05 · ≈ US$2,200.00",
    "@ Rhine Test Bank",
    "First seen today",
    "In an alert",
  ]);
  // Labels sit on the edges on a desktop; on a phone they're only in the card.
  const label = graph(page).locator(".edge-label text", { hasText: "€2,000.00 FX · ACH" });
  await expect(label).toHaveCount(info.project.name === "phone" ? 0 : 1);
  await expectLabelsClear(page);
  await expectBadgesClear(page);
  await shot(page, "day3", info.project.name);
});

test("the day window moves the graph back, with day N's marks", async ({ page }) => {
  await openE(page);
  await endDay(page, "Day 3 · Saturday");
  await expect(box(page, "Rhein Fahrzeuge Test GmbH, @ Rhine Test Bank, NEW")).toBeVisible();

  // Through day 2: no t22, so no recipient; Okonkwo-Hale and Marchetti are new again (t15, t16).
  await page.getByRole("button", { name: "Day 2", exact: true }).click();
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
  await openE(page);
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

  // t22 runs level from E's one account to its one recipient, at the far right. Scroll to it,
  // then tap 10px under the line.
  const line = edge(page, "···0006 to Rhein Fahrzeuge Test GmbH").locator("path").first();
  await line.scrollIntoViewIfNeeded();
  const at = (await line.boundingBox())!;
  const [x, y] = [at.x + at.width / 2, at.y + at.height / 2 + 10];
  if (phone) await page.touchscreen.tap(x, y);
  else await page.mouse.click(x, y);
  await expect(card(page).getByRole("paragraph").first()).toHaveText(
    "···0006 → Rhein Fahrzeuge Test GmbH",
  );
  if (phone) expect(await scroller.evaluate((el) => el.scrollLeft)).toBeGreaterThan(0);
  await shot(page, "edge-tapped", info.project.name);
});

test("on a phone the graph opens centred on the client, and again on another day", async ({
  page,
}, info) => {
  test.skip(info.project.name !== "phone", "a desktop shows the whole graph");
  await openE(page);
  await expectCentred(page, box(page, "···0006, Fixture Bank"));
  // Scrolled away, then the next day: centred again.
  await page.locator(".graph-scroll").evaluate((el) => el.scrollTo({ left: 0 }));
  await endDay(page, "Day 3 · Saturday");
  await expectCentred(page, box(page, "···0006, Fixture Bank"));
  await shot(page, "day3-centred", info.project.name);
});

// A counterparty that both pays and is paid goes in the row underneath, with an edge each way.
// The fixture has none, so E's day-3 payment to Rhein Fahrzeuge (t22) is copied, to LessonBook,
// in the view the server returns.
test("a counterparty paid and paying sits in the row underneath", async ({ page }, info) => {
  await page.route(/\/api\/v1\/games\/[^/]+(\/actions)?$/, async (route) => {
    const response = await route.fetch();
    const view = await response.json();
    const t22 = view.transactions?.find((t: { id: string }) => t.id === "t22");
    if (t22) view.transactions.push({ ...t22, id: "t22b", minute: 600, to: "acc_x_booking" });
    await route.fulfill({ response, json: view });
  });
  await openE(page);
  await endDay(page, "Day 3 · Saturday");
  const lessonBook = box(page, "LessonBook Test Ltd, @ Northgate Test Bank");
  const client = box(page, "···0006, Fixture Bank");
  await expect(lessonBook).toBeVisible();
  const [under, over] = [(await lessonBook.boundingBox())!, (await client.boundingBox())!];
  expect(under.y).toBeGreaterThan(over.y + over.height);
  await expect(edge(page, "LessonBook Test Ltd to ···0006")).toHaveCount(1);
  await expect(edge(page, "···0006 to LessonBook Test Ltd")).toHaveCount(1);
  if (info.project.name === "desktop") await expectLabelsClear(page);
  await graph(page).scrollIntoViewIfNeeded();
  await shot(page, "both-ways", info.project.name);
});
