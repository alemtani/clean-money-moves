import type { Page } from "@playwright/test";
import { expect, test } from "./player";
import { A, B, C, D, decide, decideOn, E, keepTheRest, openAt, openTheGame, startDay } from "./turns";

// The deterministic debrief (PRD §3.9), after catching the launderer.
// Expected values are worked out by hand from fixtures/scenarios/fixture/EXPECTED.md and v1.json:
// the launderer is E, Fixture School of Motoring; the cash-out is t36 at 00:50 on day 5; E's
// transactions through day 5 are t04, t05, t14, t15, t16, t21, t22, t25, t29, t30, t33 and t36,
// of which t05, t15, t16, t21, t22, t29, t30 and t36 are laundering.

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({
    path: `test-results/screenshots/${name}-${project}.png`,
    fullPage: true,
    animations: "disabled", // rows fade in; capture them settled
  });

const rows = (page: Page) => page.getByRole("table", { name: "Transactions" }).locator("tbody tr");

/** A part of the trail's days, by its heading. */
const days = (page: Page, name: string) =>
  page.getByRole("list", { name, exact: true }).getByRole("listitem");

const everyPayment = (page: Page) =>
  page.getByRole("button", { name: "Every payment, if you're curious" });

test("the debrief reveals the launderer, the trail and the other clients", async ({
  page,
}, info) => {
  // A closed and D and B kept on day 1, then E reported on day 2, before C.
  await openTheGame(page);
  await startDay(page, 1);
  await decideOn(page, [
    [A, "Close"],
    [D, "Keep watching"],
    [B, "Keep watching"],
    [E, "Keep watching"],
  ]);
  await startDay(page, 2);
  await decideOn(page, [
    [D, "Keep watching"],
    [E, "Report"],
    [C, "Close"],
  ]);
  await page.getByRole("link", { name: "See the debrief" }).click();
  await expect(page.getByText(`It was ${E}.`)).toBeVisible();

  // The trail (EXPECTED.md, "The debrief's trail"): E's one alert opens on day 1, and day 2 is
  // before day 3, the first with enough evidence.
  await expect(days(page, "The trail")).toHaveText([
    "Day 1. New alert: more than its card expects" +
      "Everything is new on day 1. [leak:walkthrough-1]You kept watching.",
    "Day 2Two more one-off senders reach the driving school. [leak:walkthrough-2]" +
      `You reported ${E}. Caught.`,
  ]);
  const after = days(page, `If you hadn't reported ${E}`);
  await expect(after).toHaveCount(3);
  await expect(after.first()).toContainText("By now there was enough evidence to report it.");
  await expect(after.first()).toContainText("A strong reason: Strangers who never paid before");
  await expect(after.last()).toHaveText(
    "Day 5Cash-out: pounds go to a new recipient at 00:50. [leak:walkthrough-5]",
  );
  await expect(page.getByRole("heading", { name: "Where the money was going" })).toBeVisible();

  // Everyone else who came in, in the case's order.
  const others = page.getByRole("list", { name: "The other clients" }).getByRole("listitem");
  await expect(others).toHaveCount(4);
  await expect(others.nth(0)).toContainText(`${A}You closed them on day 1.`);
  await expect(others.nth(0)).toContainText("The right reason: It pays the same flour mill");
  await expect(others.nth(3)).toContainText(`${D}You kept watching them on days 1 and 2.`);

  // The pattern's text is shown on request.
  const typology = page.getByText(/^Gather-scatter: money is gathered/);
  await expect(typology).toBeHidden();
  await page.getByText("The pattern: gather-scatter").click();
  await expect(typology).toBeVisible();
  await expect(rows(page)).toHaveCount(0);
  await shot(page, "debrief-caught", info.project.name);

  await everyPayment(page).click();
  // E's history runs to the cash-out, day 5 first and in time order within a day (t36 on day 5,
  // then t29 at 00:30 and t30 at 00:40 on day 4), with the laundering rows marked.
  await expect(rows(page)).toHaveCount(12);
  await expect(rows(page).nth(0)).toContainText(
    "500:50Fixture School of MotoringNorthern Car Exports Test",
  );
  // A conversion inside E's own account says so.
  await expect(rows(page).nth(1)).toContainText("(same account)");
  await expect(rows(page).nth(2)).toContainText(
    "400:40Fixture School of MotoringLiberty Instructor Academy Test",
  );
  await expect(rows(page).filter({ hasText: "Laundering" })).toHaveCount(8);
  await expect(page.locator("tr.laundering")).toHaveCount(8);
  await shot(page, "debrief-payments", info.project.name);

  await page.getByRole("link", { name: "Back to the cases" }).click();
  await expect(page.getByRole("button", { name: "See debrief" })).toBeVisible();
});

test("a report on the first day with enough evidence is told it was the day", async ({
  page,
}, info) => {
  await openAt(page, 3, E);
  await decide(page, E, "Report");
  await keepTheRest(page, [B]);
  await page.getByRole("link", { name: "See the debrief" }).click();

  // The fixture's `report_from_day` is 3 (EXPECTED.md, "The debrief's trail").
  await expect(days(page, "The trail")).toHaveCount(3);
  const day3 = days(page, "The trail").last();
  await expect(day3).toContainText("This was the day to report it.A strong reason: Strangers who");
  await expect(day3).toContainText(`You reported ${E}. Caught.`);
  await expect(page.getByText("You could have reported it here.")).toHaveCount(0);
  await expect(days(page, `If you hadn't reported ${E}`)).toHaveCount(2);
  await shot(page, "debrief-caught-on-the-day", info.project.name);
});

// The debrief's table of the launderer's transactions fits its panel too: no sideways scroll,
// and every amount shown lies inside it.
test("the debrief's transactions fit their panel", async ({ page }) => {
  await openAt(page, 1, E);
  await decide(page, E, "Report");
  await page.getByRole("link", { name: "See the debrief" }).click();
  await everyPayment(page).click();
  const scroller = page.locator(".raw-scroll");
  await expect(scroller.locator("tbody tr").first()).toBeVisible();
  expect(await scroller.evaluate((e) => e.scrollWidth - e.clientWidth)).toBe(0);
  const box = (await scroller.boundingBox())!;
  for (const cell of await scroller.locator("td.amount:visible").all()) {
    const at = (await cell.boundingBox())!;
    expect(at.x + at.width, (await cell.textContent()) ?? "").toBeLessThanOrEqual(box.x + box.width);
  }
});
