import type { BrowserContext, Page } from "@playwright/test";
import { expect, test } from "./player";
import { A, client, D, decide, decision, E, heading, openTheGame, playTo, startDay } from "./turns";

// The same game in two tabs. Two pages in one context share the player's token, as two tabs do. An
// action taken on a view the other tab has moved past is refused as stale (`412`): the tab redraws
// as now and says its action wasn't applied. The queue is EXPECTED.md's.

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

test("a decision on a client the other tab already decided on isn't applied to the next", async ({
  page,
  context,
}, info) => {
  await openTheGame(page);
  await startDay(page, 1);
  const b = await secondTab(context, page);
  await decide(page, A, "Keep watching");
  await expect(client(page).getByRole("heading")).toHaveText(D);

  await decide(b, A, "Report");
  await expect(b.getByRole("alert")).toHaveText(
    'This game moved on in another tab. Your "Report" wasn\'t applied.',
  );
  await expect(b.getByRole("alert")).toHaveClass("banner warning");
  // Redrawn as now, with both reports left.
  await expect(client(b).getByRole("heading")).toHaveText(D);
  await expect(b.getByText("2 reports left")).toBeVisible();
  await shot(b, "stale-decision", info.project.name);

  // The next one is on the current view: it applies, and the notice goes.
  await decision(b, "Keep watching").click();
  await expect(b.getByText("1 more waiting")).toBeVisible();
  await expect(b.getByRole("alert")).toHaveCount(0);
});

test("starting a day the other tab started isn't applied twice", async ({ page, context }) => {
  await openTheGame(page);
  const b = await secondTab(context, page);
  await startDay(page, 1);
  await expect(client(page).getByRole("heading")).toHaveText(A);
  await startDay(b, 1);
  await expect(b.getByRole("alert")).toHaveText(
    'This game moved on in another tab. Your "Start day" wasn\'t applied.',
  );
  await expect(client(b).getByRole("heading")).toHaveText(A);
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
  await expect(b.getByRole("alert")).toHaveText(
    'This game moved on in another tab. Your "Close" wasn\'t applied.',
  );
  await shot(b, "stale-verdict", info.project.name);
});
