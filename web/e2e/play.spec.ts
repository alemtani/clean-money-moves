import type { Page } from "@playwright/test";
import { expect, test } from "./player";
import {
  A,
  B,
  client,
  D,
  decide,
  E,
  heading,
  keepTheRest,
  openTheGame,
  playTo,
  startDay,
} from "./turns";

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

test("a day that's over is kept and sent again until it gets through", async ({ page }, info) => {
  await openTheGame(page);
  // Deciding doesn't need the network: nothing is sent until the day is over.
  const keys: string[] = [];
  let online = false;
  await page.route("**/api/v1/games/*/actions", (route) => {
    keys.push(route.request().headers()["idempotency-key"] ?? "");
    return online ? route.continue() : route.abort("internetdisconnected");
  });
  await startDay(page, 1);
  await decide(page, A, "Close");
  await keepTheRest(page, [D, B]);
  expect(keys).toEqual([]);

  await keepTheRest(page, [E]);
  const tryNow = page.getByRole("button", { name: "Try now" });
  await expect(page.getByRole("alert")).toContainText("They're saved on this device");
  await expect(tryNow).toBeEnabled();
  await shot(page, "offline", info.project.name);

  // It's still there after a reload, and goes by itself once there's a connection.
  await page.reload();
  await expect(page.getByRole("alert")).toContainText("They're saved on this device");
  online = true;
  await page.evaluate(() => dispatchEvent(new Event("online")));
  await expect(heading(page)).toHaveText("Day 2 · Friday");
  // A was closed.
  await expect(page.getByText("3 clients are waiting to see you.")).toBeVisible();
  // One day, one key, however often it was sent.
  expect(keys.length).toBeGreaterThan(3);
  expect(new Set(keys).size).toBe(1);
  // Nothing of it is left on the device.
  await expect.poll(() => page.evaluate(() => JSON.stringify(localStorage))).not.toContain("ftml.day");
});

test("giving up without a connection can be tried again", async ({ page }) => {
  await openTheGame(page);
  await page.route("**/actions", (route) => route.abort());
  await page.getByRole("button", { name: "Give up" }).click();
  await page.getByRole("button", { name: "Confirm give up" }).click();
  await expect(page.getByRole("alert")).toContainText("No connection.");
  await page.unroute("**/actions");
  await page.getByRole("button", { name: "Try again" }).click();
  await expect(heading(page)).toHaveText("You gave up");
});
