import { expect, type Page, test } from "@playwright/test";

// The briefing is a pop-up over day 2, where the game opens, with the primer (How to play) open the first time, and
// reopens from the case line on any day.

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({ path: `test-results/screenshots/${name}-${project}.png` });

const briefing = (page: Page) => page.getByRole("dialog", { name: "Briefing" });
const day = (page: Page) => page.getByRole("heading", { level: 2, name: /^Day / });

async function start(page: Page) {
  await page.goto("/");
  await page.getByRole("button", { name: "Start", exact: true }).click();
  await expect(briefing(page)).toBeVisible();
}

test("starting a case opens the briefing over day 2, with How to play open", async ({
  page,
}, info) => {
  await start(page);
  await expect(
    briefing(page).getByRole("heading", { name: "Five on Fixture Street" }),
  ).toBeVisible();
  await expect(briefing(page)).toContainText("Your bank: Fixture Bank (United Kingdom)");
  await expect(page).toHaveURL(/#\/games\/[^/]+$/);
  await expect(briefing(page).locator("summary")).toHaveText([
    "How to play",
    "Reading a transaction",
  ]);
  for (const point of [
    "You're the senior analyst.",
    "One day at a time.",
    "EDD, Close or SAR.",
    "One SAR a day, two in all.",
    "Never close the launderer.",
    "Alerts are leads, not answers.",
    "You only see your bank.",
    "The score.",
  ]) {
    await expect(briefing(page).getByText(point)).toBeVisible();
  }
  await expect(briefing(page)).toContainText("To close, name exactly what matches it.");
  await expect(briefing(page)).toContainText("Help has the glossary, the alert rules");
  await expect(briefing(page)).toContainText("signs a client is fine to close");
  await shot(page, "briefing-first", info.project.name);

  // The primer ends on a sample transaction, folded until tapped.
  const example = briefing(page).getByRole("table", { name: "Example transaction" });
  await expect(example).toBeHidden();
  await briefing(page).getByText("Reading a transaction").click();
  await expect(example).toBeVisible();
  await expect(briefing(page).getByText("Reference.")).toBeVisible();
  await shot(page, "briefing-reading", info.project.name);

  await briefing(page).getByRole("button", { name: "Start day 2" }).click();
  await expect(briefing(page)).toBeHidden();
  await expect(day(page)).toHaveText("Day 2 · Friday");
});

test("Escape closes the briefing, and Back from the day goes to the case list", async ({
  page,
}) => {
  await start(page);
  await page.keyboard.press("Escape");
  await expect(briefing(page)).toBeHidden();
  await expect(day(page)).toHaveText("Day 2 · Friday");
  await page.goBack();
  await expect(page.getByRole("heading", { name: "Your cases" })).toBeVisible();
});

test("Back closes the briefing", async ({ page }) => {
  await start(page);
  await page.goBack();
  await expect(briefing(page)).toBeHidden();
  await expect(day(page)).toHaveText("Day 2 · Friday");
});

test("a refresh keeps the briefing open", async ({ page }) => {
  await start(page);
  await page.reload();
  await expect(briefing(page)).toBeVisible();
});

test("the briefing reopens later, with How to play folded", async ({ page }, info) => {
  await start(page);
  await briefing(page).getByRole("button", { name: "Start day 2" }).click();
  await page.getByRole("button", { name: "End day" }).click();
  await expect(day(page)).toHaveText("Day 3 · Saturday");

  await page.getByRole("button", { name: "Briefing" }).click();
  await expect(briefing(page)).toBeVisible();
  await expect(briefing(page).getByText("One day at a time.")).toBeHidden();
  await shot(page, "briefing-reopened", info.project.name);
  await briefing(page).getByRole("button", { name: "Close" }).click();
  await expect(day(page)).toHaveText("Day 3 · Saturday");
});
