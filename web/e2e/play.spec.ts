import type { Page } from "@playwright/test";
import { expect, test } from "./player";
import { A, client, D, decide, decision, E, heading, openTheGame, playTo, startDay } from "./turns";

// Leaving and coming back, and a connection that drops, on the fixture.

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({
    path: `test-results/screenshots/${name}-${project}.png`,
    fullPage: true,
    animations: "disabled",
  });

test("a reload, and the case list, come back to the same client", async ({ page }, info) => {
  await openTheGame(page);
  await playTo(page, 2, D);
  await page.reload();
  await expect(heading(page)).toHaveText("Day 2 · Friday");
  await expect(client(page).getByRole("heading")).toHaveText(D);

  await page.getByRole("link", { name: "Your cases" }).click();
  await expect(page.getByRole("button", { name: "Resume" })).toBeVisible();
  await expect(page.getByText("Score")).toHaveCount(0);
  await shot(page, "case-list-resume", info.project.name);
  await page.getByRole("button", { name: "Resume" }).click();
  await expect(client(page).getByRole("heading")).toHaveText(D);
});

test("a day that hasn't started is still to start after a reload", async ({ page }) => {
  await openTheGame(page);
  await page.reload();
  await expect(heading(page)).toHaveText("Day 1 · Thursday");
  await expect(page.getByRole("button", { name: "Start day 1" })).toBeVisible();
});

test("an ended case shows its score on the list, and opens its debrief", async ({ page }, info) => {
  await openTheGame(page);
  await playTo(page, 1, E);
  await decide(page, E, "Report");
  await expect(heading(page)).toHaveText("You caught the launderer");
  await page.getByRole("link", { name: "Your cases" }).click();
  // EXPECTED.md, "Scoring": a first report on day 1 with everyone else kept.
  await expect(page.getByRole("listitem")).toContainText("Score: 700");
  await expect(page.getByRole("button", { name: "Resume" })).toHaveCount(0);
  await shot(page, "case-list-ended", info.project.name);
  await page.getByRole("button", { name: "See debrief" }).click();
  await expect(page.getByText(`It was ${E}.`)).toBeVisible();
});

test("Try again resubmits the same decision after the connection drops", async ({
  page,
}, info) => {
  await openTheGame(page);
  await startDay(page, 1);

  // Every attempt fails in the network (the client's own retries included) until we let one
  // through. Each carries the same Idempotency-Key: it's one intent.
  const keys: string[] = [];
  let online = false;
  await page.route("**/api/v1/games/*/actions", (route) => {
    keys.push(route.request().headers()["idempotency-key"] ?? "");
    return online ? route.continue() : route.abort("internetdisconnected");
  });

  await decide(page, A, "Close");
  const tryAgain = page.getByRole("button", { name: "Try again" });
  await expect(tryAgain).toBeVisible({ timeout: 10_000 });
  await expect(tryAgain).toBeInViewport();
  await page.screenshot({
    path: `test-results/screenshots/offline-${info.project.name}.png`,
    animations: "disabled",
  });
  await expect(client(page).getByRole("heading")).toHaveText(A);

  online = true;
  await tryAgain.click();
  await expect(client(page).getByRole("heading")).toHaveText(D);
  await expect(tryAgain).toHaveCount(0);
  await expect(decision(page, "Close")).toBeEnabled();
  expect(keys).toHaveLength(4); // three attempts, then the Try again
  expect(new Set(keys).size).toBe(1);
});
