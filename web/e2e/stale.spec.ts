import { type BrowserContext, expect, type Page, test } from "@playwright/test";

// P0.5: the same game in two tabs. Two pages in one context share the player's token, as two
// tabs do. An action taken on a view the other tab has moved past is refused as stale (`412`):
// the tab redraws as now and says its action wasn't applied. Expected values from
// fixtures/scenarios/fixture/EXPECTED.md: C (Testmoor Athletic FC) is innocent, and the game opens
// at the end of day 2, a Friday.

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({ path: `test-results/screenshots/${name}-${project}.png`, fullPage: true });

const heading = (page: Page) => page.getByRole("heading", { level: 2 });
const tab = (page: Page, name: string) => page.getByRole("tab", { name });

async function twoTabsOnDay2(context: BrowserContext): Promise<[Page, Page]> {
  const a = await context.newPage();
  await a.goto("/");
  await a.getByRole("button", { name: "Start" }).click();
  await a.getByRole("button", { name: "Start day 2" }).click();
  await expect(heading(a)).toHaveText("Day 2 · Friday");
  const b = await context.newPage();
  await b.goto(a.url());
  await expect(heading(b)).toHaveText("Day 2 · Friday");
  return [a, b];
}

async function fileSarOn(page: Page, client: string) {
  await tab(page, client).click();
  await page.getByRole("button", { name: `File SAR on ${client}` }).click();
  await page.getByRole("button", { name: "Confirm SAR" }).click();
}

test("a SAR in one tab, then a SAR in the other: the second says it wasn't applied", async ({
  context,
}, info) => {
  const [a, b] = await twoTabsOnDay2(context);
  await fileSarOn(a, "Testmoor Athletic FC");
  await expect(heading(a)).toHaveText("Day 3 · Saturday");

  await fileSarOn(b, "Test Street Bakery");
  await expect(b.getByRole("alert")).toHaveText(
    "This game moved on in another tab. Your SAR on Test Street Bakery wasn't applied.",
  );
  // A warning, styled apart from the morning banner it sits above.
  await expect(b.getByRole("alert")).toHaveClass("banner warning");
  // Redrawn as now: A's SAR, not B's, used one of the two.
  await expect(heading(b)).toHaveText("Day 3 · Saturday");
  await expect(b.getByText("1 SAR left")).toBeVisible();
  await expect(b.getByRole("status")).toHaveText(
    "Testmoor Athletic FC isn't the launderer. They're cleared.",
  );
  await shot(b, "stale-sar", info.project.name);

  // The next action from B is on the current view: it applies, and the notice goes.
  await fileSarOn(b, "Fixture School of Motoring");
  await expect(heading(b)).toHaveText("Nicked. [leak:verdict-caught]");
  await expect(b.getByRole("alert")).toHaveCount(0);
});

test("End day in one tab, then End day in the other: the second says it wasn't applied", async ({
  context,
}) => {
  const [a, b] = await twoTabsOnDay2(context);
  await a.getByRole("button", { name: "End day" }).click();
  await expect(heading(a)).toHaveText("Day 3 · Saturday");

  await b.getByRole("button", { name: "End day" }).click();
  await expect(b.getByRole("alert")).toHaveText(
    "This game moved on in another tab. Your End day wasn't applied.",
  );
  // One day passed, not two.
  await expect(heading(b)).toHaveText("Day 3 · Saturday");
});

test("a SAR that ends the game in one tab, then End day in the other: the verdict says so", async ({
  context,
}, info) => {
  const [a, b] = await twoTabsOnDay2(context);
  await fileSarOn(a, "Fixture School of Motoring");
  await expect(heading(a)).toHaveText("Nicked. [leak:verdict-caught]");

  await b.getByRole("button", { name: "End day" }).click();
  await expect(heading(b)).toHaveText("Nicked. [leak:verdict-caught]");
  await expect(b.getByRole("alert")).toHaveText(
    "This game moved on in another tab. Your End day wasn't applied.",
  );
  await expect(b.getByRole("alert")).toHaveClass("banner warning");
  await shot(b, "stale-verdict", info.project.name);
});
