import type { Page } from "@playwright/test";
import { expect, test } from "./player";
import { decide, reasonBox } from "./decide";

// Underlined words, which say what they mean in a bubble when asked, and the reason box's prompts.

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({ path: `test-results/screenshots/${name}-${project}.png` });

const BAKERY = "Test Street Bakery";

const bubble = (page: Page) => page.getByRole("tooltip");
const word = (page: Page, name: string) => page.getByRole("button", { name, exact: true });

async function openTheGame(page: Page) {
  await page.goto("/");
  await page.getByRole("button", { name: "Start", exact: true }).click();
  await page.getByRole("button", { name: "Start day 2" }).click();
}

test("an underlined word says what it means when clicked, and closes again", async ({
  page,
}, info) => {
  await page.goto("/");
  await expect(bubble(page)).toBeHidden();
  await word(page, "laundering money").click();
  await expect(bubble(page)).toHaveText(
    "Passing dirty money through ordinary-looking accounts until nobody can tell where it came from.",
  );
  await shot(page, "word-laundering", info.project.name);
  await word(page, "laundering money").click();
  await expect(bubble(page)).toBeHidden();

  // By keyboard: Enter opens it, Escape closes it.
  await word(page, "laundering money").focus();
  await page.keyboard.press("Enter");
  await expect(bubble(page)).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(bubble(page)).toBeHidden();
});

test("the client's card explains its odd words, inside the screen", async ({ page }, info) => {
  await openTheGame(page);
  await page.getByRole("tab", { name: BAKERY }).click();
  await word(page, "Word on the street").click();
  const gossip = page.getByText("Gossip about a client, not evidence.");
  await expect(gossip).toBeVisible();
  await shot(page, "word-on-the-street", info.project.name);

  await page.getByText("Expected activity").click();
  await expect(gossip).toBeHidden();
  await word(page, "Money in a day").click();
  const expected = page
    .getByRole("tooltip")
    .filter({ hasText: "Real banks set this by the month.", visible: true });
  await expect(expected).toHaveText(
    "What the client said to expect. Real banks set this by the month.",
  );
  const box = (await expected.boundingBox())!;
  const { width, height } = page.viewportSize()!;
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(width);
  expect(box.y).toBeGreaterThanOrEqual(0);
  expect(box.y + box.height).toBeLessThanOrEqual(height);
});

test("the reports left say what a report is", async ({ page }, info) => {
  await openTheGame(page);
  await word(page, "2 reports left").click();
  await expect(page.getByText("Each one files a suspicious activity report (SAR).")).toBeVisible();
  await shot(page, "word-report", info.project.name);
});

test("an empty reason box asks for the reason that fits the choice", async ({ page }, info) => {
  await openTheGame(page);
  await decide(page, BAKERY, "Close");
  await expect(reasonBox(page, "Close")).toHaveAttribute("placeholder", "What matches their card?");
  await decide(page, BAKERY, "Report");
  await expect(reasonBox(page, "Report")).toHaveAttribute("placeholder", "What looks wrong?");
  await reasonBox(page, "Report").scrollIntoViewIfNeeded();
  await shot(page, "decision-report", info.project.name);
});
