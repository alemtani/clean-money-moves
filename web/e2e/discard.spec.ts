import { expect, type Page, test } from "@playwright/test";

// The dev reset's "Discard game" on the case list (DECISIONS.md). The E2E server runs in dev
// mode, so the case list says `dev_mode: true`. The fixture's one case is "Five on Fixture
// Street"; it opens on day 2, a Friday.

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({ path: `test-results/screenshots/${name}-${project}.png`, fullPage: true });

const discard = (page: Page) => page.getByRole("button", { name: "Discard game" });

async function startAndLeave(page: Page) {
  await page.goto("/");
  await page.getByRole("button", { name: "Start" }).click();
  await page.getByRole("button", { name: "Start day 2" }).click();
  await page.getByRole("button", { name: "End day" }).click();
  await expect(page.getByRole("heading", { level: 2 })).toHaveText("Day 3 · Saturday");
  await page.getByRole("link", { name: "Your cases" }).click();
  await expect(page.getByRole("button", { name: "Resume" })).toBeVisible();
}

test("a case not started offers no discard", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Start" })).toBeVisible();
  await expect(discard(page)).toHaveCount(0);
});

test("discarding a game asks first, then the case starts again from day 2", async ({
  page,
}, info) => {
  await startAndLeave(page);
  await shot(page, "discard-button", info.project.name);
  await discard(page).click();
  await expect(page.getByText("Discard this game? It can't be undone.")).toBeVisible();
  await shot(page, "discard-confirm", info.project.name);
  await page.getByRole("button", { name: "Confirm discard" }).click();

  await expect(page.getByRole("button", { name: "Start" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Resume" })).toHaveCount(0);
  await expect(discard(page)).toHaveCount(0);
  await page.getByRole("button", { name: "Start" }).click();
  await page.getByRole("button", { name: "Start day 2" }).click();
  await expect(page.getByRole("heading", { level: 2 })).toHaveText("Day 2 · Friday");
});

test("cancel keeps the game", async ({ page }) => {
  await startAndLeave(page);
  await discard(page).click();
  await page.getByRole("button", { name: "Cancel" }).click();
  await expect(page.getByText("Discard this game? It can't be undone.")).toHaveCount(0);
  await page.getByRole("button", { name: "Resume" }).click();
  await expect(page.getByRole("heading", { level: 2 })).toHaveText("Day 3 · Saturday");
});
