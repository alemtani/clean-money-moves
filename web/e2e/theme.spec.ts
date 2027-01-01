import { expect, test } from "./player";

// The theme (DECISIONS.md, "Theme"): the app's name, decorative markers kept out of what a screen
// reader hears, and motion off under reduced motion.

test("the app is called Clean Money Moves", async ({ page }) => {
  await page.goto("/");
  await expect(page).toHaveTitle("Clean Money Moves");
  await expect(page.getByRole("banner")).toContainText("Clean Money Moves");
});

test("decorative markers stay out of accessible names", async ({ page }) => {
  await page.goto("/");
  // The title's prompt and cursor, and the brackets round links, are CSS only.
  await expect(
    page.getByRole("heading", { level: 1, name: "Your cases", exact: true }),
  ).toBeVisible();
  await page.getByRole("button", { name: "Start", exact: true }).click();
  await expect(
    page.getByRole("heading", { level: 1, name: "Five on Fixture Street", exact: true }),
  ).toBeVisible();
  await page.getByRole("dialog").getByRole("button", { name: "Start", exact: true }).click();
  await page.getByRole("button", { name: "Start day 1" }).click();
  await expect(page.getByRole("link", { name: "Your cases", exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Every payment" }).click();
  await expect(page.getByRole("table", { name: "Transactions", exact: true })).toBeVisible();
});

test("screens don't animate under reduced motion", async ({ browser }) => {
  const context = await browser.newContext({ reducedMotion: "reduce" });
  const page = await context.newPage();
  await page.goto("/");
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  // The screen's fade-in, and the cursor after the title.
  const animations = await page.evaluate(() => [
    getComputedStyle(document.querySelector("main")!).animationName,
    getComputedStyle(document.querySelector("h1")!, "::after").animationName,
  ]);
  expect(animations).toEqual(["none", "none"]);
  await context.close();
});
