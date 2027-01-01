import type { BrowserContext, Page } from "@playwright/test";
import { expect, test } from "./player";
import {
  A,
  client,
  D,
  decide,
  E,
  heading,
  keepTheRest,
  openTheGame,
  playTo,
  startDay,
} from "./turns";

// The same game in two tabs. Two pages in one context share the player's token and the day on the
// device, as two tabs do. The tab that finishes the day first sends it; the other's is refused as
// stale (`412`): it redraws as now and says its day wasn't applied. The queue is EXPECTED.md's.

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({
    path: `test-results/screenshots/${name}-${project}.png`,
    animations: "disabled",
  });

async function secondTab(context: BrowserContext, a: Page): Promise<Page> {
  const b = await context.newPage();
  await b.goto(a.url());
  return b;
}

const NOTICE = "This game moved on in another tab. What you decided here wasn't applied.";

test("a day the other tab already sent isn't applied twice", async ({ page, context }, info) => {
  await openTheGame(page);
  await playTo(page, 1, E);
  const b = await secondTab(context, page);
  await expect(client(b).getByRole("heading")).toHaveText(E);
  await keepTheRest(page, [E]);
  await expect(heading(page)).toHaveText("Day 2 · Friday");

  await decide(b, E, "Report");
  await expect(b.getByRole("alert")).toHaveText(NOTICE);
  await expect(b.getByRole("alert")).toHaveClass("banner warning");
  // Redrawn as now, with both reports left.
  await expect(heading(b)).toHaveText("Day 2 · Friday");
  await expect(b.getByText("2 reports left")).toBeVisible();
  await shot(b, "stale-day", info.project.name);

  // The notice goes once the player goes on.
  await startDay(b, 2);
  await expect(client(b).getByRole("heading")).toHaveText(A);
  await expect(b.getByRole("alert")).toHaveCount(0);
});

test("a day the other tab started goes on from where it got to", async ({ page, context }) => {
  await openTheGame(page);
  const b = await secondTab(context, page);
  await expect(heading(b)).toHaveText("Day 1 · Thursday");
  await startDay(page, 1);
  await decide(page, A, "Close");
  await startDay(b, 1);
  await expect(client(b).getByRole("heading")).toHaveText(D);
});

test("a report that ends the game in one tab: the other's verdict says so", async ({
  page,
  context,
}, info) => {
  await openTheGame(page);
  await playTo(page, 1, E);
  const b = await secondTab(context, page);
  await decide(page, E, "Report");
  await expect(heading(page)).toHaveText("You caught the launderer");

  await decide(b, E, "Close");
  await expect(heading(b)).toHaveText("You caught the launderer");
  await expect(b.getByRole("alert")).toHaveText(NOTICE);
  await shot(b, "stale-verdict", info.project.name);
});
