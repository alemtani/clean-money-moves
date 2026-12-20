import { expect, type Page, test } from "@playwright/test";

// Help: a pop-up of static pages behind a menu, over the case list or any game screen.

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({ path: `test-results/screenshots/${name}-${project}.png` });

const help = (page: Page) => page.getByRole("dialog", { name: "Help" });
const title = (page: Page) => help(page).getByRole("heading", { level: 1 });
const sections = (page: Page) => help(page).locator("summary");

async function openHelp(page: Page) {
  await page.goto("/");
  await page.getByRole("button", { name: "About the game and how to play" }).click();
  await expect(help(page)).toBeVisible();
}

async function openPage(page: Page, name: string) {
  await help(page).getByRole("button", { name: "Help menu" }).click();
  await help(page)
    .getByRole("navigation", { name: "Help menu" })
    .getByRole("button", { name })
    .click();
  await expect(title(page)).toHaveText(name);
}

test("help opens over the case list on Getting started", async ({ page }, info) => {
  await openHelp(page);
  await expect(title(page)).toHaveText("Getting started");
  await expect(sections(page)).toHaveText(["How to play", "Reading a transaction"]);
  await expect(help(page).getByText("One day at a time.")).toBeVisible();
  await expect(help(page).getByRole("table", { name: "Example transaction" })).toBeHidden();
  await shot(page, "help-getting-started", info.project.name);

  await help(page).getByText("Reading a transaction").click();
  await expect(help(page).getByRole("table", { name: "Example transaction" })).toBeVisible();
});

test("the menu leads to each page", async ({ page }, info) => {
  await openHelp(page);
  await help(page).getByRole("button", { name: "Help menu" }).click();
  await shot(page, "help-menu", info.project.name);
  await help(page).getByRole("button", { name: "Help menu" }).click();

  await openPage(page, "Strategy");
  await expect(sections(page)).toHaveText([
    "Red flags",
    "Traps: suspicious-looking, often innocent",
    "Signs a client is fine to close",
    "Tips",
  ]);
  await help(page).getByText("Traps: suspicious-looking, often innocent").click();
  await expect(help(page).getByText("An alert.", { exact: true })).toBeVisible();
  await expect(help(page).getByText("No alerts.")).toBeVisible();
  await help(page).getByText("Signs a client is fine to close").click();
  await expect(help(page).getByText("Say exactly what matches.")).toBeVisible();
  await expect(help(page).getByText("A one-off that stays put.")).toBeVisible();
  await help(page).getByText("A one-off that stays put.").scrollIntoViewIfNeeded();
  await shot(page, "help-fine-to-close", info.project.name);
  await help(page).getByText("Tips", { exact: true }).click();
  await expect(help(page).getByText("Close for a reason.")).toBeVisible();
  await shot(page, "help-strategy", info.project.name);

  await openPage(page, "Learn more");
  await expect(sections(page)).toHaveText([
    "Glossary",
    "Alert rules",
    "Payment formats",
    "Laundering patterns",
    "How this differs from a real bank",
    "Future extensions",
  ]);
  await help(page).getByText("Glossary").click();
  await expect(help(page).getByText("CDD.")).toBeVisible();
  await expect(help(page).getByText("EDD.")).toBeVisible();
  await help(page).getByText("EDD.").scrollIntoViewIfNeeded();
  await shot(page, "help-glossary", info.project.name);
  await help(page).getByText("Alert rules").click();
  for (const rule of [
    "Rapid movement of funds.",
    "Funnel in.",
    "Funnel out.",
    "Activity above expected profile.",
    "Change from previous activity.",
    "Same or similar amounts.",
    "Round amounts.",
    "Foreign activity.",
  ]) {
    await expect(help(page).getByText(rule)).toBeVisible();
  }
  await help(page).getByText("Rapid movement of funds.").scrollIntoViewIfNeeded();
  await shot(page, "help-alert-rules", info.project.name);
  await help(page).getByText("Payment formats").click();
  await expect(help(page).getByText("Reinvestment.")).toBeVisible();
  await help(page).getByText("Laundering patterns").click();
  await expect(help(page).getByText("Bipartite.")).toBeVisible();
  await help(page).getByText("Future extensions").click();
  await expect(help(page).getByText("Cash reports.")).toBeVisible();
  // Daily expected activity is a stated simplification.
  await help(page).getByText("How this differs from a real bank").click();
  await expect(help(page).getByText(/a real KYC file states expected activity a month/)).toBeVisible();
  await expect(help(page).getByText(/real EDD asks the client for documents and explanations/)).toBeVisible();
  await help(page).getByText(/real EDD asks the client/).scrollIntoViewIfNeeded();
  await shot(page, "help-real-bank", info.project.name);

  await openPage(page, "Acknowledgments");
  await expect(
    help(page).getByRole("link", { name: "Community Data License Agreement" }),
  ).toHaveAttribute("href", "https://cdla.dev/sharing-1-0/");
});

test("Close, Escape and Back each close help", async ({ page }) => {
  await openHelp(page);
  await help(page).getByRole("button", { name: "Close" }).click();
  await expect(help(page)).toBeHidden();

  await page.getByRole("button", { name: "About the game and how to play" }).click();
  await page.keyboard.press("Escape");
  await expect(help(page)).toBeHidden();

  await page.getByRole("button", { name: "About the game and how to play" }).click();
  await page.goBack();
  await expect(help(page)).toBeHidden();
  await expect(page.getByRole("heading", { name: "Your cases" })).toBeVisible();
});

test("help opens over the day view and closes onto the same tab", async ({ page }, info) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Start", exact: true }).click();
  await page.getByRole("button", { name: "Start day 2" }).click();
  await page.getByRole("tab", { name: "Fixture School of Motoring", exact: true }).click();

  await page.getByRole("button", { name: "Help" }).click();
  await expect(title(page)).toHaveText("Getting started");
  await shot(page, "help-over-day", info.project.name);
  await help(page).getByRole("button", { name: "Close" }).click();

  await expect(page.getByRole("heading", { level: 2 }).first()).toHaveText("Day 2 · Friday");
  await expect(
    page.getByRole("tab", { name: "Fixture School of Motoring", exact: true }),
  ).toHaveAttribute("aria-selected", "true");
});
