import { expect, type Page, test } from "@playwright/test";
import { choice, decide, reasonBox } from "./decide";

// What the game explains, at the moment it's needed: the hint on a choice the first time it's
// made, the others as they come up, and the bubble on an underlined word.

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({ path: `test-results/screenshots/${name}-${project}.png` });

const BAKERY = "Test Street Bakery";
const TRAVEL = "Test Travel";
const SCHOOL = "Fixture School of Motoring";

const hint = (page: Page) => page.getByRole("note");
const bubble = (page: Page) => page.getByRole("tooltip");
const word = (page: Page, name: string) => page.getByRole("button", { name, exact: true });

async function openTheGame(page: Page) {
  await page.goto("/");
  await page.getByRole("button", { name: "Start", exact: true }).click();
  await page.getByRole("button", { name: "Start day 2" }).click();
}

const gotIt = (page: Page) => hint(page).getByRole("button", { name: "Got it" }).click();

test("one hint at a time: the card, then the alerts, then the clock after a day", async ({
  page,
}, info) => {
  await openTheGame(page);
  await expect(hint(page)).toContainText(
    "This card is what the client told the bank to expect. Does their money match it?",
  );
  await shot(page, "hint-card", info.project.name);
  // It waits on every client until it's dismissed, and never comes back after.
  await page.getByRole("tab", { name: TRAVEL }).click();
  await expect(hint(page)).toContainText("This card is what");
  await gotIt(page);
  // Test Travel has an alert by day 2.
  await expect(hint(page)).toContainText(
    "The bank's software flags unusual activity. Many alerts are false alarms.",
  );
  await hint(page).scrollIntoViewIfNeeded();
  await shot(page, "hint-alert", info.project.name);
  await gotIt(page);
  await expect(hint(page)).toHaveCount(0);
  await page.reload();
  await expect(page.getByRole("tab", { name: TRAVEL })).toBeVisible();
  await expect(hint(page)).toHaveCount(0);

  await page.getByRole("button", { name: "End day" }).click();
  await expect(hint(page)).toContainText(
    "The launderer cashes out on a day nobody can tell you. Don't wait for certainty.",
  );
  await hint(page).scrollIntoViewIfNeeded();
  await shot(page, "hint-cashout", info.project.name);
});

test("a choice explains itself until its hint is dismissed, for every client", async ({
  page,
}, info) => {
  await openTheGame(page);
  await gotIt(page);
  await page.getByRole("tab", { name: TRAVEL }).click();
  await gotIt(page);

  await page.getByRole("tab", { name: BAKERY }).click();
  // Every client starts on Keep watching: nothing to explain until it's picked.
  await expect(hint(page)).toHaveCount(0);
  await choice(page, BAKERY, "Report").check();
  await expect(hint(page)).toContainText(
    "You're saying they're the launderer. This files a suspicious activity report (SAR). You get two, one per day, and hear back the next morning.",
  );
  await expect(reasonBox(page, "Report")).toHaveAttribute("placeholder", "What looks wrong?");
  await hint(page).scrollIntoViewIfNeeded();
  await shot(page, "hint-report", info.project.name);

  await choice(page, BAKERY, "Close").check();
  await expect(hint(page)).toContainText(
    "You're saying they're innocent. You'll find out about the client at the end.",
  );
  await expect(reasonBox(page, "Close")).toHaveAttribute("placeholder", "What matches their card?");
  await gotIt(page);
  await expect(hint(page)).toHaveCount(0);

  await choice(page, BAKERY, "Keep watching").check();
  await expect(hint(page)).toContainText(
    "You'll look again tomorrow. Banks call this enhanced due diligence, or EDD.",
  );

  // Dismissed once is dismissed everywhere; the others still wait.
  await decide(page, SCHOOL, "Close");
  await expect(hint(page)).toHaveCount(0);
  await choice(page, SCHOOL, "Report").check();
  await expect(hint(page)).toBeVisible();
});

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
