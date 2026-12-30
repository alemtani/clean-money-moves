import type { Locator, Page } from "@playwright/test";
import { expect, test } from "./player";
import { decide, endTheDay } from "./decide";

// The debrief's score (PRD §3.6). Expected values are worked out by hand from
// fixtures/scenarios/fixture/EXPECTED.md ("Scoring") and v1.json: k = 5, so N = 3 and max = 30;
// the launderer is E, Fixture School of Motoring; A is Test Street Bakery, B Robin Testwell,
// C Testmoor Athletic FC, D Test Travel. The stub Jev (jev-stub.mjs) grades every reason 1, or
// the credit a reason carries as "[p=…]".

const A = "Test Street Bakery";
const B = "Robin Testwell";
const C = "Testmoor Athletic FC";
const D = "Test Travel";
const E = "Fixture School of Motoring";

// The score's section alone: the debrief below it is long and shown by debrief.spec.ts.
const shot = (page: Page, name: string, project: string) =>
  page.locator("section.score").screenshot({
    path: `test-results/screenshots/${name}-${project}.png`,
    animations: "disabled",
  });

const heading = (page: Page) => page.getByRole("heading", { level: 2 });
const points = (page: Page) =>
  page.getByRole("list", { name: "Points by client" }).getByRole("listitem");
const brackets = (page: Page) => page.getByRole("table", { name: "Brackets" }).getByRole("row");

/** The score opens to how it was worked out. */
const openTheScore = (page: Page) => page.locator("section.score summary").click();

/** The points sit to the right of the reason and the credit it got, level with them. */
async function besideItsPoints(row: Locator) {
  const said = (await row.locator(".said").boundingBox())!;
  const earned = (await row.locator(".earned").boundingBox())!;
  expect(earned.x).toBeGreaterThanOrEqual(said.x + said.width);
  expect(earned.y).toBeGreaterThanOrEqual(said.y);
  expect(earned.y + earned.height).toBeLessThanOrEqual(said.y + said.height + 1);
}

async function openTheGame(page: Page) {
  await page.goto("/");
  await page.getByRole("button", { name: "Start" }).click();
  await page.getByRole("button", { name: "Start day 2" }).click();
  await expect(heading(page)).toHaveText("Day 2 · Friday");
}

async function endDay(page: Page, day: number) {
  await endTheDay(page);
  await expect(heading(page)).toHaveText(new RegExp(`^Day ${day} `));
}

async function seeTheDebrief(page: Page) {
  await expect(heading(page)).toHaveText("You caught the launderer");
  await page.getByRole("link", { name: "See the debrief" }).click();
  await expect(page.getByRole("heading", { name: "Debrief" })).toBeVisible();
  await expect(page.getByText(/^Bracket:/)).toBeHidden();
  await openTheScore(page);
}

test("a first-attempt catch on day 2 scores 559, with its bracket and rubric", async ({
  page,
}) => {
  await openTheGame(page);
  await decide(page, E, "Report", "Strangers paying in once.");
  await endTheDay(page);
  await seeTheDebrief(page);

  await expect(page.getByRole("heading", { name: "Your score: 559" })).toBeVisible();
  await expect(page.getByText("Bracket: 1st attempt, day 2 (500–599).")).toBeVisible();
  await expect(brackets(page)).toHaveText([
    "1st attempt, day 2500–599Yours",
    "1st attempt, day 3400–499",
    "1st attempt, day 4300–399",
    "2nd attempt, day 3200–299",
    "2nd attempt, day 4100–199",
    "Not caught0–99",
  ]);
  await expect(points(page)).toHaveText([
    `${A}Still open at the end, innocent: half points3 of 6 points`,
    `${B}Still open at the end, innocent: half points3 of 6 points`,
    `${C}Still open at the end, innocent: half points3 of 6 points`,
    `${D}Still open at the end, innocent: half points3 of 6 points`,
    `${E}SAR on day 2 caught them“Strangers paying in once.”Full credit for this reason6 of 6 points`,
  ]);
  await expect(page.getByText("You earned 18 of 30 points.")).toBeVisible();
});

// PRD §3.6's worked example, C's reason graded 0.45, a credit of 0.5: B closed on day 2 earns
// 3 + 3 × 2 ÷ 2 = 6, C closed on day 3 earns 3 + 2 × 1.5 ÷ 2 = 4.5, the wrong SAR on D 0, E caught
// on day 4 on the second attempt 2N × p = 6, A open 3. Earned 19.5: 100 + ⌊99 × 19.5 ÷ 30⌋ = 164.
test("the worked example, C's reason graded 0.45, scores 164", async ({ page }, info) => {
  await openTheGame(page);
  await decide(page, B, "Close", "Wages in, rent out, as his card says.");
  await endDay(page, 3);
  await decide(page, C, "Close", "One day of renewals, the money stayed put. [p=0.45]");
  await decide(page, D, "Report", "Lots of foreign payments.");
  await endDay(page, 4);
  await decide(page, E, "Report", "Strangers paying in once, then money going abroad.");
  await endTheDay(page);
  await seeTheDebrief(page);

  await expect(page.getByRole("heading", { name: "Your score: 164" })).toBeVisible();
  await expect(page.getByText("Bracket: 2nd attempt, day 4 (100–199).")).toBeVisible();
  await expect(page.locator("tr.yours")).toHaveText("2nd attempt, day 4100–199Yours");
  await expect(points(page)).toHaveText([
    `${A}Still open at the end, innocent: half points3 of 6 points`,
    `${B}Closed on day 2, innocent“Wages in, rent out, as his card says.”Full credit for this reason6 of 6 points`,
    `${C}Closed on day 3, innocent“One day of renewals, the money stayed put. [p=0.45]”Half credit for this reason4.5 of 6 points`,
    `${D}SAR on day 3, innocent“Lots of foreign payments.”0 of 6 points`,
    `${E}SAR on day 4 caught them“Strangers paying in once, then money going abroad.”Full credit for this reason6 of 6 points`,
  ]);
  await expect(page.getByText("You earned 19.5 of 30 points.")).toBeVisible();
  for (const row of await points(page).filter({ hasText: "“" }).all()) await besideItsPoints(row);
  await shot(page, "score-worked-example", info.project.name);
});

test("giving up scores in the bottom bracket, the launderer never reported", async ({ page }) => {
  await openTheGame(page);
  await page.getByRole("button", { name: "Give up" }).click();
  await page.getByRole("button", { name: "Confirm give up" }).click();
  await page.getByRole("link", { name: "See the debrief" }).click();
  await openTheScore(page);
  await expect(page.getByRole("heading", { name: "Your score: 39" })).toBeVisible();
  await expect(page.getByText("Bracket: Not caught (0–99).")).toBeVisible();
  await expect(points(page).last()).toHaveText(`${E}Never reported, the launderer0 of 6 points`);
  await expect(page.getByText("You earned 12 of 30 points.")).toBeVisible();
});
