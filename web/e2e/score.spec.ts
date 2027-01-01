import type { Page } from "@playwright/test";
import { expect, test } from "./player";
import { A, B, C, D, decideOn, E, openTheGame, startDay } from "./turns";

// The debrief's score (PRD §3.6). Expected values are worked out by hand in
// fixtures/scenarios/fixture/EXPECTED.md, "Scoring".

// The score's section alone: the debrief below it is long and shown by debrief.spec.ts.
const shot = (page: Page, name: string, project: string) =>
  page.locator("section.score").screenshot({
    path: `test-results/screenshots/${name}-${project}.png`,
    animations: "disabled",
  });

const closed = (page: Page) =>
  page.getByRole("list", { name: "Alerts closed by client" }).getByRole("listitem");
const brackets = (page: Page) => page.getByRole("table", { name: "Brackets" }).getByRole("row");

/** Opens the debrief, and the score to how it was worked out. */
async function seeTheScore(page: Page) {
  await page.getByRole("link", { name: "See the debrief" }).click();
  await expect(page.getByText(/^Bracket:/)).toBeHidden();
  await page.locator("section.score summary").click();
}

test("the top score: everyone closed and the launderer reported on day 1", async ({ page }) => {
  await openTheGame(page);
  await startDay(page, 1);
  await decideOn(page, [
    [A, "Close"],
    [D, "Close"],
    [B, "Close"],
    [E, "Report"],
  ]);
  await seeTheScore(page);
  await expect(page.getByRole("heading", { name: "Your score: 799" })).toBeVisible();
  await expect(page.getByText("Bracket: 1st report, day 1 (700–799).")).toBeVisible();
  await expect(brackets(page)).toHaveText([
    "1st report, day 1700–799Yours",
    "1st report, day 2600–699",
    "1st report, day 3500–599",
    "1st report, day 4400–499",
    "2nd report, day 2300–399",
    "2nd report, day 3200–299",
    "2nd report, day 4100–199",
    "Not caught0–99",
  ]);
  await expect(
    page.getByText("You closed 3 of the 3 alerts that came up: 99 of 99 points."),
  ).toBeVisible();
});

test("the worked example scores 122", async ({ page }, info) => {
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
    [D, "Report"],
    [E, "Keep watching"],
    [C, "Keep watching"],
  ]);
  await startDay(page, 3);
  await decideOn(page, [
    [E, "Keep watching"],
    [A, "Close"],
    [B, "Keep watching"],
    [D, "Keep watching"],
  ]);
  await startDay(page, 4);
  await decideOn(page, [
    [E, "Report"],
    [D, "Keep watching"],
  ]);
  await seeTheScore(page);
  await expect(page.getByRole("heading", { name: "Your score: 122" })).toBeVisible();
  await expect(page.locator("tr.yours")).toHaveText("2nd report, day 4100–199Yours");
  await expect(
    page.getByText("You closed 2 of the 9 alerts that came up: 22 of 99 points."),
  ).toBeVisible();
  await expect(closed(page)).toHaveText([
    `${A}2 alerts closed`,
    `${B}0 alerts closed`,
    `${C}0 alerts closed`,
    `${D}0 alerts closed`,
    `${E}0 alerts closed`,
  ]);
  await shot(page, "score-worked-example", info.project.name);
});

test("giving up before anyone comes in scores 0", async ({ page }) => {
  await openTheGame(page);
  await page.getByRole("button", { name: "Give up" }).click();
  await page.getByRole("button", { name: "Confirm give up" }).click();
  await seeTheScore(page);
  await expect(page.getByRole("heading", { name: "Your score: 0" })).toBeVisible();
  await expect(page.getByText("Bracket: Not caught (0–99).")).toBeVisible();
  await expect(page.getByText("No alerts came up to close.")).toBeVisible();
  await expect(closed(page)).toHaveCount(0);
  await expect(page.getByRole("region", { name: "The other clients" })).toHaveCount(0);
});
