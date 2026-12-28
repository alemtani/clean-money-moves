import type { Page } from "@playwright/test";
import { signInAs, tester } from "./accounts";
import { expect, test } from "./player";

// Starting a ranked case over, which only a tester may (DESIGN.md §6.3). The fixture's one case is
// "Five on Fixture Street"; it opens on day 2, a Friday. Practice's is in practice.spec.ts.

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({
    path: `test-results/screenshots/${name}-${project}.png`,
    fullPage: true,
    animations: "disabled",
  });

const startOver = (page: Page) => page.getByRole("button", { name: "Start over", exact: true });

async function startAndLeave(page: Page) {
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Start", exact: true })).toBeVisible();
  await expect(startOver(page)).toHaveCount(0);
  await page.getByRole("button", { name: "Start", exact: true }).click();
  await page.getByRole("button", { name: "Start day 2" }).click();
  await page.getByRole("button", { name: "End day" }).click();
  await expect(page.getByRole("heading", { level: 2 })).toHaveText("Day 3 · Saturday");
  await page.getByRole("link", { name: "Your cases" }).click();
  await expect(page.getByRole("button", { name: "Resume" })).toBeVisible();
}

test("a signed-in player can't start a ranked case over", async ({ page }, info) => {
  await startAndLeave(page);
  await expect(startOver(page)).toHaveCount(0);
  await shot(page, "ranked-signed-in", info.project.name);
});

test("a tester's start over asks first, then opens a new game on day 2", async ({ page }, info) => {
  await signInAs(page.context(), tester("over", info));
  await startAndLeave(page);
  await shot(page, "ranked-tester", info.project.name);
  await startOver(page).click();
  await expect(page.getByText("Start over? This game will be deleted.")).toBeVisible();
  await shot(page, "start-over-confirm", info.project.name);
  await page.getByRole("button", { name: "Delete and start over" }).click();

  await page.getByRole("button", { name: "Start day 2" }).click();
  await expect(page.getByRole("heading", { level: 2 })).toHaveText("Day 2 · Friday");
});

test("cancel keeps the game", async ({ page }, info) => {
  await signInAs(page.context(), tester("cancel", info));
  await startAndLeave(page);
  await startOver(page).click();
  await page.getByRole("button", { name: "Cancel" }).click();
  await expect(page.getByText("Start over? This game will be deleted.")).toHaveCount(0);
  await page.getByRole("button", { name: "Resume" }).click();
  await expect(page.getByRole("heading", { level: 2 })).toHaveText("Day 3 · Saturday");
});

test("a start over that can't reach the server keeps the game and says so", async ({
  page,
}, info) => {
  await signInAs(page.context(), tester("offline", info));
  await startAndLeave(page);
  await page.route("**/api/v1/games/*", (route) => route.abort());
  await startOver(page).click();
  await page.getByRole("button", { name: "Delete and start over" }).click();
  await expect(page.getByRole("alert")).toContainText("Couldn't start over");
  await page.unroute("**/api/v1/games/*");
  await page.getByRole("button", { name: "Resume" }).click();
  await expect(page.getByRole("heading", { level: 2 })).toHaveText("Day 3 · Saturday");
});
