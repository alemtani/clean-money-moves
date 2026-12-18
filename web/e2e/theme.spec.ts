import { expect, type Page, test } from "@playwright/test";

// M2 theme (DECISIONS.md, "Theme"): the app's name, decorative markers kept out of what a screen
// reader hears, and motion off under reduced motion. Then the whole flow on the fixture, one
// screenshot per screen, as the PR's evidence. Names are from fixtures/scenarios/fixture/v1.json:
// C (Fixture School of Motoring) is the launderer, D (Testmoor Athletic FC) a decoy.

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({
    path: `test-results/screenshots/theme-${name}-${project}.png`,
    fullPage: true,
    // Fade-ins finish before the capture.
    animations: "disabled",
  });

const day = (page: Page) => page.getByRole("heading", { level: 2 });

test("the app is called Clean Money Moves", async ({ page }) => {
  await page.goto("/");
  await expect(page).toHaveTitle("Clean Money Moves");
  await expect(page.getByRole("banner")).toHaveText("Clean Money Moves");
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
  await page.getByRole("button", { name: "Start day 2" }).click();
  await expect(page.getByRole("link", { name: "Your cases", exact: true })).toBeVisible();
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

test("the whole flow, themed", async ({ page }, info) => {
  const project = info.project.name;
  await page.goto("/");
  await page.getByRole("button", { name: "Start", exact: true }).waitFor();
  await shot(page, "01-cases", project);
  await page.getByRole("button", { name: "Start", exact: true }).click();
  await page.getByRole("button", { name: "Start day 2" }).waitFor();
  await shot(page, "02-briefing", project);
  await page.getByRole("button", { name: "Start day 2" }).click();
  await expect(day(page)).toHaveText("Day 2 · Friday");
  await shot(page, "03-day-2", project);

  await page.getByRole("tab", { name: "Testmoor Athletic FC" }).click();
  await page.getByRole("button", { name: "File SAR on Testmoor Athletic FC" }).click();
  await page.getByLabel("Why (optional)").fill("Burst of new senders after the match.");
  await shot(page, "04-sar-form", project);
  await page.getByRole("button", { name: "Confirm SAR" }).click();
  await expect(day(page)).toHaveText("Day 3 · Saturday");
  await expect(page.getByRole("status")).toHaveText(
    "Testmoor Athletic FC isn't the launderer. They're cleared.",
  );
  await shot(page, "05-day-3-cleared", project);

  await page.getByRole("tab", { name: "Fixture School of Motoring" }).click();
  await page.getByRole("button", { name: "Give up" }).click();
  await shot(page, "06-give-up-confirm", project);
  await page.getByRole("button", { name: "Cancel" }).click();
  await page.getByRole("button", { name: "File SAR on Fixture School of Motoring" }).click();
  await page.getByRole("button", { name: "Confirm SAR" }).click();
  await expect(page.getByRole("status")).toHaveText(
    "Your SAR on Fixture School of Motoring came back: they're the launderer.",
  );
  await shot(page, "07-verdict", project);
  await page.getByRole("link", { name: "See the debrief" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Debrief", exact: true })).toBeVisible();
  await shot(page, "08-debrief", project);
});
