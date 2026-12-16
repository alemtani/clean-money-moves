import { expect, type Locator, type Page, test } from "@playwright/test";
import { expectBadgesClear, expectLabelsClear } from "./labels";

// The debrief's flow graph (PRD §3.6), after catching the launderer at the end of day 2.
// Expected values are worked out by hand from fixtures/scenarios/fixture/v1.json and EXPECTED.md:
// C (Fixture School of Motoring, acc_c1) launders through six hops, in time order: t06
// Pennyworth → C £900 (d1 14:00), the hidden hop Upstream Holder → Okonkwo-Hale £1,250 = $1,562.50
// (d1 23:00), t18 Okonkwo-Hale → C £1,200 (d2 15:30), t19 Marchetti → C £700 (d2 16:10), t27 C →
// Rhein Fahrzeuge €2,000 (d3 09:05) and the cash-out t36 C → Liberty Instructor Academy $1,500
// (d4 00:40). t26 and t35 are conversions inside acc_c1: no hop.

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({
    path: `test-results/screenshots/flow-${name}-${project}.png`,
    fullPage: true,
    animations: "disabled",
  });

const graph = (page: Page) => page.getByRole("group", { name: "How the money moved" });
const box = (page: Page, name: string) => graph(page).getByRole("img", { name, exact: true });
const card = (page: Page) => page.getByRole("region", { name: "Details" });
const replay = (page: Page) => page.getByRole("group", { name: "Replay" });
const back = (page: Page) => replay(page).getByRole("button", { name: "◀ Step" });
const next = (page: Page) => replay(page).getByRole("button", { name: "Step ▶" });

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

async function catchCOnDay2(page: Page) {
  await page.goto("/");
  await page.getByRole("button", { name: "Start", exact: true }).click();
  await page.getByRole("button", { name: "Start day 1" }).click();
  await page.getByRole("button", { name: "End day" }).click();
  await expect(page.getByRole("heading", { level: 2 })).toHaveText("Day 2 · Friday");
  await page.getByRole("tab", { name: "Fixture School of Motoring", exact: true }).click();
  await page.getByRole("button", { name: "File SAR on Fixture School of Motoring" }).click();
  await page.getByRole("button", { name: "Confirm SAR" }).click();
  await page.getByRole("link", { name: "See the debrief" }).click();
}

test("the flow graph shows every hop, hidden ones included, numbered in time order", async ({
  page,
}, info) => {
  await catchCOnDay2(page);
  await expect(
    box(page, "Fixture School of Motoring, ···0003 · your client, LAUNDERER"),
  ).toBeVisible();
  await expect(
    box(page, "Upstream Holder [leak:hidden-account], other bank, not yours"),
  ).toBeVisible();
  await expect(box(page, "A. Pennyworth, @ Kestrel Test Bank")).toBeVisible();
  await expect(
    box(page, "Liberty Instructor Academy Test, @ Liberty Test Bank, CASH-OUT"),
  ).toBeVisible();
  // Seven accounts and six hops: four laundering, one hidden, the cash-out. Only hops are buttons.
  await expect(graph(page).getByRole("img")).toHaveCount(7);
  await expect(graph(page).getByRole("button")).toHaveCount(6);
  await expect(graph(page).locator("g.edge.edge-laundering")).toHaveCount(4);
  await expect(graph(page).locator("g.edge.edge-hidden")).toHaveCount(1);
  await expect(graph(page).locator("g.edge.edge-cashout")).toHaveCount(1);
  await expect(graph(page).locator(".edge-label .step text")).toHaveText([
    "1",
    "2",
    "3",
    "4",
    "5",
    "6",
  ]);
  // Labels sit on the hops on a desktop; on a phone they're only in the card.
  const label = graph(page).locator(".edge-label text", { hasText: "hidden hop" });
  await expect(label).toHaveCount(info.project.name === "phone" ? 0 : 1);
  await expect(replay(page)).toContainText("all 6 hops · d1 → d4");
  await expectLabelsClear(page);
  await expectBadgesClear(page);
  await shot(page, "all", info.project.name);

  // Tapping a hop shows its details.
  await graph(page)
    .getByRole("button", { name: "Upstream Holder [leak:hidden-account] to B. Okonkwo-Hale" })
    .focus();
  await page.keyboard.press("Enter");
  await expect(card(page)).toContainText("Hop 2 of 6");
  await expect(card(page).getByRole("paragraph")).toHaveText([
    "Upstream Holder [leak:hidden-account] → B. Okonkwo-Hale",
    "hidden hop",
    "d1 23:00 · US$1,562.50",
    "Between other banks: hidden from you",
  ]);
});

test("the replay steps through the hops in time order and back to all of them", async ({
  page,
}, info) => {
  await catchCOnDay2(page);
  await expect(back(page)).toBeDisabled();

  await next(page).click();
  await expect(replay(page)).toContainText("hop 1 of 6 · d1 14:00");
  await expect(graph(page).locator("g.edge")).toHaveCount(1);
  await expect(card(page).getByRole("paragraph")).toHaveText([
    "A. Pennyworth → Fixture School of Motoring",
    "£900.00 · ACH",
    "d1 14:00 · ≈ US$1,125.00",
  ]);

  await next(page).click();
  await expect(replay(page)).toContainText("hop 2 of 6 · d1 23:00");
  await expect(graph(page).locator("g.edge")).toHaveCount(2);
  await expect(card(page)).toContainText("Between other banks: hidden from you");
  await shot(page, "step2", info.project.name);

  for (const when of ["d2 15:30", "d2 16:10", "d3 09:05"]) {
    await next(page).click();
    await expect(replay(page)).toContainText(when);
  }
  await next(page).click();
  await expect(replay(page)).toContainText("hop 6 of 6 · d4 00:40");
  await expect(next(page)).toBeDisabled();
  await expect(card(page).getByRole("paragraph")).toHaveText([
    "Fixture School of Motoring → Liberty Instructor Academy Test",
    "US$1,500.00 FX · ACH",
    "d4 00:40",
    "The cash-out: the last payment",
  ]);

  // Back down to hop 1, then to every hop.
  for (let k = 5; k >= 1; k--) {
    await back(page).click();
    await expect(replay(page)).toContainText(`hop ${k} of 6`);
  }
  await back(page).click();
  await expect(replay(page)).toContainText("all 6 hops · d1 → d4");
  await expect(graph(page).locator("g.edge")).toHaveCount(6);
  await expect(back(page)).toBeDisabled();
  await expect(card(page)).toHaveText("Tap a line for its details.");
});

// Hops the fixture lacks, added to the debrief the server returns: three more from Okonkwo-Hale
// to C on day 2 (four in all between the pair), and C paying Pennyworth back on day 3, a cycle.
test("repeated hops and a cycle keep their labels apart", async ({ page }, info) => {
  await page.route(/\/api\/v1\/games\/[^/]+\/debrief$/, async (route) => {
    const response = await route.fetch();
    const debrief = await response.json();
    const hop = { from: "acc_x_s2", to: "acc_c1", day: 2, amount_usd: 1500, visible: true };
    debrief.flow.edges.push(
      ...[1020, 1080, 1140].map((minute) => ({ ...hop, minute })),
      { ...hop, from: "acc_c1", to: "acc_x_s1", day: 3, minute: 720 },
    );
    await route.fulfill({ response, json: debrief });
  });
  await catchCOnDay2(page);
  await expect(replay(page)).toContainText("all 10 hops · d1 → d4");
  await expect(graph(page).locator(".edge-label .step text")).toHaveCount(10);
  const pennyworth = box(page, "A. Pennyworth, @ Kestrel Test Bank");
  const client = box(page, "Fixture School of Motoring, ···0003 · your client, LAUNDERER");
  const [under, over] = [(await pennyworth.boundingBox())!, (await client.boundingBox())!];
  expect(under.y).toBeGreaterThan(over.y + over.height);
  await expectLabelsClear(page);
  await expectBadgesClear(page);
  await graph(page).scrollIntoViewIfNeeded();
  await shot(page, "repeats-cycle", info.project.name);
});

test("on a phone the flow graph opens centred on the launderer", async ({ page }, info) => {
  test.skip(info.project.name !== "phone", "a desktop shows the whole graph");
  await catchCOnDay2(page);
  const launderer = box(page, "Fixture School of Motoring, ···0003 · your client, LAUNDERER");
  await expectCentred(page, launderer);
});
