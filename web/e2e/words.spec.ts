import type { Page } from "@playwright/test";
import { expect, test } from "./player";
import { A, openAt } from "./turns";

// Underlined words, which say what they mean in a bubble when asked.

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({ path: `test-results/screenshots/${name}-${project}.png` });

const bubble = (page: Page) => page.getByRole("tooltip");
const word = (page: Page, name: string) => page.getByRole("button", { name, exact: true });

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

test("the client's card says where its expected amounts come from, inside the screen", async ({ page }, info) => {
  await openAt(page, 1, A);
  await word(page, "Expected a day").click();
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
  await shot(page, "word-expected", info.project.name);
});

test("the reports left say what a report is", async ({ page }, info) => {
  await openAt(page, 1, A);
  await word(page, "2 reports left").click();
  await expect(page.getByText("Each one files a suspicious activity report (SAR).")).toBeVisible();
  await shot(page, "word-report", info.project.name);
});
