import type { Page } from "@playwright/test";
import { expect, test } from "./player";
import { decide, endTheDay } from "./decide";

// Grading the reasons, which starts when the game ends (DESIGN.md §6.7), against the stub Jev
// (jev-stub.mjs): "[slow]" holds its answer back for 3 s, "[fail]" fails the round. The bracket
// shows at once; the points wait for the grading. Expected values from
// fixtures/scenarios/fixture/EXPECTED.md ("Scoring"): a first-attempt catch of E on day 2,
// A–D open, is 500 + ⌊99 × 18 ÷ 30⌋ = 559 with E's reason graded 1.

const E = "Fixture School of Motoring";

const shot = (page: Page, name: string, project: string) =>
  page.locator("section.score").screenshot({
    path: `test-results/screenshots/${name}-${project}.png`,
    animations: "disabled",
  });

const status = (page: Page) => page.locator("section.score").getByRole("status");

/** Ends the game on day 2 by reporting E, leaving the verdict screen up. */
async function reportEOnDay2(page: Page, reason: string) {
  await page.goto("/");
  await page.getByRole("button", { name: "Start" }).click();
  await page.getByRole("button", { name: "Start day 2" }).click();
  await decide(page, E, "Report", reason);
  await endTheDay(page);
}

async function catchEOnDay2(page: Page, reason: string) {
  await reportEOnDay2(page, reason);
  await page.getByRole("link", { name: "See the debrief" }).click();
  await expect(page.getByRole("heading", { name: "Debrief" })).toBeVisible();
  await page.locator("section.score summary").click();
}

test("the points show grading until the reasons are graded, then the score", async ({
  page,
}, info) => {
  await catchEOnDay2(page, "Strangers paying in once. [slow]");

  await expect(status(page)).toHaveText("Grading your reasons…");
  await expect(page.getByRole("heading", { name: "Your score", exact: true })).toBeVisible();
  await expect(page.getByText("Bracket: 1st attempt, day 2 (500–599).")).toBeVisible();
  await expect(page.getByRole("list", { name: "Points by client" })).toHaveCount(0);
  await shot(page, "grading-pending", info.project.name);

  await expect(page.getByRole("heading", { name: "Your score: 559" })).toBeVisible();
  await expect(status(page)).toHaveCount(0);
  await expect(page.getByText("Earned 18 of 30: 500 + ⌊99 × 18 ÷ 30⌋ = 559.")).toBeVisible();
  await shot(page, "grading-ready", info.project.name);

  // The score is stored: opening the debrief again shows it at once.
  await page.reload();
  await expect(page.getByRole("heading", { name: "Your score: 559" })).toBeVisible();
});

test("a failed grading says the points aren't ready yet, and the bracket stands", async ({
  page,
}, info) => {
  await catchEOnDay2(page, "Strangers paying in once. [fail]");

  await expect(status(page)).toHaveText(
    "We couldn't work out your points yet. We'll keep trying, and they'll show up here.",
  );
  await expect(page.getByRole("heading", { name: "Your score", exact: true })).toBeVisible();
  await expect(page.locator("tr.yours")).toHaveText("1st attempt, day 2500–599Yours");
  await expect(page.getByRole("list", { name: "Points by client" })).toHaveCount(0);
  await shot(page, "grading-failed", info.project.name);
});

test("the case list shows grading, then the score, and stops asking", async ({ page }, info) => {
  let asked = 0;
  page.on("request", (request) => {
    if (request.url().endsWith("/api/v1/scenarios")) asked++;
  });
  await reportEOnDay2(page, "Strangers paying in once. [slow]");
  await page.getByRole("link", { name: "Your cases" }).click();

  const score = page.getByRole("listitem").getByRole("status");
  await expect(score).toHaveText("Grading your reasons…");
  await page.screenshot({
    path: `test-results/screenshots/case-list-grading-${info.project.name}.png`,
    animations: "disabled",
  });
  await expect(score).toHaveText("Score: 559");
  await page.screenshot({
    path: `test-results/screenshots/case-list-score-${info.project.name}.png`,
    animations: "disabled",
  });

  const askedByNow = asked;
  await page.waitForTimeout(2500);
  expect(asked).toBe(askedByNow);
});

test("the case list says a score isn't ready when grading failed", async ({ page }, info) => {
  await reportEOnDay2(page, "Strangers paying in once. [fail]");
  await page.getByRole("link", { name: "Your cases" }).click();

  await expect(page.getByRole("listitem").getByRole("status")).toHaveText(
    "Your score isn't ready yet",
  );
  await page.screenshot({
    path: `test-results/screenshots/case-list-failed-${info.project.name}.png`,
    animations: "disabled",
  });
});
