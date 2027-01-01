import type { Page } from "@playwright/test";
import { expect, test } from "./player";
import {
  A,
  B,
  C,
  client,
  D,
  decide,
  decideOn,
  decision,
  E,
  heading,
  keepTheRest,
  news,
  openTheGame,
  playTo,
  startDay,
} from "./turns";

// The queue (DESIGN.md §2, §6.1): one client at a time, a decision on each, the results when the day
// is over, and every ending. Expected values are worked out by hand from EXPECTED.md ("The queue", "The state
// machine on the fixture"): E launders from day 1, the last day of play is 4 and there are two
// reports. Each ending's words are DESIGN.md §2.2's.

const shot = (page: Page, name: string, project: string, fullPage = false) =>
  page.screenshot({
    path: `test-results/screenshots/queue-${name}-${project}.png`,
    fullPage,
    animations: "disabled",
  });

const seeTheDebrief = (page: Page) => page.getByRole("link", { name: "See the debrief" }).click();
const trail = (page: Page) =>
  page.getByRole("list", { name: "The trail", exact: true }).getByRole("listitem");

test("a day opens on how many are waiting, and brings them in one at a time", async ({
  page,
}, info) => {
  await openTheGame(page);
  await expect(page.getByText("4 clients are waiting to see you.")).toBeVisible();
  await expect(page.getByText("2 reports left")).toBeVisible();
  // Nobody's name or card shows before the day starts.
  await expect(page.getByText(A)).toHaveCount(0);
  await shot(page, "1-day-opens", info.project.name);

  await startDay(page, 1);
  await expect(client(page).getByRole("heading")).toHaveText(A);
  await expect(page.getByText("3 more waiting")).toBeVisible();
  await expect(news(page)).toHaveCount(0);
  await shot(page, "2-first-client", info.project.name);

  // The day and the decisions stay on the screen however far the page is scrolled.
  await page.evaluate(() => scrollTo(0, document.body.scrollHeight));
  await expect(heading(page)).toBeInViewport();
  for (const name of ["Close", "Keep watching", "Report"] as const)
    await expect(decision(page, name)).toBeInViewport({ ratio: 1 });
  // Nothing of the page is stuck behind the decisions.
  const last = (await page.getByRole("button", { name: "Give up" }).boundingBox())!;
  const bar = (await page.getByRole("group", { name: "Your decision" }).boundingBox())!;
  expect(last.y + last.height).toBeLessThanOrEqual(bar.y);
  await shot(page, "3-scrolled", info.project.name);

  // The next client shows at once, from the top of their page. The result waits for the day's end.
  await decision(page, "Close").click();
  await expect(client(page).getByRole("heading")).toHaveText(D);
  await expect(news(page)).toHaveCount(0);
  await expect(page.getByText("2 more waiting")).toBeVisible();
  await expect(heading(page)).toBeFocused();
  await expect(heading(page)).toBeInViewport();

  await keepTheRest(page, [D, B]);
  await expect(page.getByText("Nobody else waiting")).toBeVisible();
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBe(0);
});

test("the next day tells who left, and a closed client comes back with a new alert", async ({
  page,
}, info) => {
  await openTheGame(page);
  await startDay(page, 1);
  await decideOn(page, [
    [A, "Close"],
    [D, "Keep watching"],
    [B, "Keep watching"],
    [E, "Keep watching"],
  ]);
  // Each result, and who left by themselves: B's only alert stopped after day 1.
  await expect(news(page).getByRole("paragraph")).toHaveText([
    `You closed ${A}: 1 alert, 1 point.`,
    `You're keeping watch on ${D}, ${B} and ${E}.`,
    `${B}'s alerts have stopped, so they're off your desk.`,
  ]);
  await expect(page.getByText("3 clients are waiting to see you.")).toBeVisible();
  await shot(page, "5-next-day", info.project.name);

  await startDay(page, 2);
  await decideOn(page, [
    [D, "Keep watching"],
    [E, "Keep watching"],
    [C, "Keep watching"],
  ]);
  await startDay(page, 3);
  await decideOn(page, [
    [D, "Keep watching"],
    [E, "Keep watching"],
  ]);
  // A is back: al_6, round amounts. The alert closed on day 1 stays quiet though it goes on.
  await expect(client(page).getByRole("heading")).toHaveText(A);
  await expect(page.getByText("You closed them on day 1.")).toBeVisible();
  await expect(page.getByRole("region", { name: /^Alerts/ }).locator(".alert-rule")).toHaveText([
    "Round amounts",
  ]);
  await shot(page, "6-back-again", info.project.name);
});

test("a wrong report is told when the day is over, and turns Report off until then", async ({
  page,
}, info) => {
  await openTheGame(page);
  await startDay(page, 1);
  await expect(decision(page, "Report")).toBeEnabled();
  await decide(page, A, "Report");
  // Nothing says how it went, and the rest of the day goes on.
  await expect(client(page).getByRole("heading")).toHaveText(D);
  await expect(news(page)).toHaveCount(0);
  await expect(page.getByRole("button", { name: "1 report left" })).toBeVisible();
  await expect(decision(page, "Report")).toBeDisabled();
  await expect(page.getByText("One report a day. You can report again tomorrow.")).toBeVisible();
  await shot(page, "7-reported", info.project.name);

  await keepTheRest(page, [D, B, E]);
  await expect(news(page).getByRole("paragraph").first()).toHaveText(
    `You reported ${A}: nothing illegal in what you've seen so far. You have 1 report left.`,
  );
  await shot(page, "8-wrong-report", info.project.name);
  await startDay(page, 2);
  await expect(decision(page, "Report")).toBeEnabled();
  // The second wrong report ends it, once the day is over.
  await decide(page, D, "Report");
  await keepTheRest(page, [E, C]);
  await expect(heading(page)).toHaveText("You're out of reports");
  await expect(
    page.getByText("Both went to innocent clients, and the launderer got away."),
  ).toBeVisible();
  await shot(page, "verdict-out-of-reports", info.project.name);
});

test("caught: a report on the launderer ends the game when the day is over", async ({
  page,
}, info) => {
  await openTheGame(page);
  await playTo(page, 2, E);
  await decide(page, E, "Report");
  // C is behind them.
  await decide(page, C, "Close");
  await expect(heading(page)).toHaveText("You caught the launderer");
  await expect(page.getByText("Your report went in before the money got away.")).toBeVisible();
  await expect(page.getByRole("group", { name: "Your decision" })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Give up" })).toHaveCount(0);
  // Not the last day of play: no near miss.
  await expect(page.getByText("The last payment was due out")).toHaveCount(0);
  await shot(page, "verdict-caught", info.project.name);

  // The game is over for good: a reload comes back to the verdict.
  await page.reload();
  await expect(heading(page)).toHaveText("You caught the launderer");
  await seeTheDebrief(page);
  await expect(trail(page).last()).toContainText(`You reported ${E}. Caught.`);
});

test("caught on the last day: the near miss", async ({ page }, info) => {
  await openTheGame(page);
  await playTo(page, 4, E);
  await decide(page, E, "Report");
  await expect(heading(page)).toHaveText("You caught the launderer");
  // The cash-out, t36, is at 00:50 on day 5.
  await expect(page.getByText("The last payment was due out at 00:50")).toBeVisible();
  await shot(page, "verdict-near-miss", info.project.name);
});

test("closing the launderer while they launder ends the game", async ({ page }, info) => {
  await openTheGame(page);
  await playTo(page, 1, E);
  await decide(page, E, "Close");
  await expect(heading(page)).toHaveText("You closed the launderer");
  await expect(
    page.getByText("The money was already moving, and nobody is watching it now."),
  ).toBeVisible();
  await shot(page, "verdict-closed-launderer", info.project.name);
  await seeTheDebrief(page);
  await expect(page.getByText(`It was ${E}.`)).toBeVisible();
  await expect(trail(page).last()).toContainText(`You closed ${E}, and the money got away.`);
});

test("money gone: everyone kept to the end", async ({ page }, info) => {
  await openTheGame(page);
  await playTo(page, 4, E);
  await decide(page, E, "Keep watching");
  await expect(heading(page)).toHaveText("The money's gone");
  await expect(page.getByText("The launderer cashed out before you reported them.")).toBeVisible();
  await shot(page, "verdict-money-gone", info.project.name);
  await seeTheDebrief(page);
  await expect(trail(page)).toHaveCount(4);
  await expect(page.getByRole("list", { name: "After your last day" })).toContainText("Day 5");
});

test("giving up asks first, and ends the game on that day", async ({ page }, info) => {
  await openTheGame(page);
  const giveUp = page.getByRole("button", { name: "Give up" });
  const question = page.getByText("Give up this case? It ends as a loss.");
  await giveUp.click();
  await expect(question).toBeVisible();
  await page.getByRole("button", { name: "Cancel" }).click();
  await expect(question).toHaveCount(0);
  await playTo(page, 1, D);

  await giveUp.click();
  await question.scrollIntoViewIfNeeded();
  await shot(page, "give-up-confirm", info.project.name);
  await page.getByRole("button", { name: "Confirm give up" }).click();
  await expect(heading(page)).toHaveText("You gave up");
  await expect(page.getByText("The case is closed, and the launderer got away.")).toBeVisible();
  await shot(page, "verdict-gave-up", info.project.name);
  await seeTheDebrief(page);
  // E was behind D in the queue.
  await expect(trail(page).last()).toContainText("They were still waiting to be seen.");
  await expect(page.getByRole("list", { name: "After you gave up" })).toBeVisible();
});
