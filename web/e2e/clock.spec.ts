import type { Page, Request } from "@playwright/test";
import { expect, test } from "./player";
import {
  A,
  B,
  client,
  D,
  decide,
  decision,
  E,
  heading,
  keepTheRest,
  news,
  openTheGame,
  startDay,
} from "./turns";

// The day's clock (DESIGN.md §6.1): two minutes, kept on the device. The queue is EXPECTED.md's.

const timer = (page: Page) => page.getByRole("timer", { name: "Time left today" });

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({
    path: `test-results/screenshots/clock-${name}-${project}.png`,
    animations: "disabled",
  });

/** The day that `act` sends. */
async function sent(page: Page, act: () => Promise<unknown>) {
  const isDay = (r: Request) => r.method() === "POST" && r.url().endsWith("/actions");
  const [request] = await Promise.all([page.waitForRequest(isDay), act()]);
  const { started_at, ended_at, decisions } = request.postDataJSON();
  return {
    lasted: ended_at - started_at,
    decided: decisions.map((d: { client: string; decision: string }) => [d.client, d.decision]),
  };
}

test("when the time is up, whoever is left is kept under watch", async ({ page }, info) => {
  await page.clock.install();
  await openTheGame(page);
  await expect(page.getByText("You have two minutes.")).toBeVisible();
  await expect(timer(page)).toHaveCount(0);
  await startDay(page, 1);
  await expect(timer(page)).toHaveText(/^(2:00|1:59)$/);
  await shot(page, "1-start", info.project.name);
  await decide(page, A, "Close");

  // It runs on over the clients, and over a refresh.
  await page.clock.fastForward(60_000);
  await expect(timer(page)).toHaveText(/^0:5\d$/);
  await page.reload();
  await expect(client(page).getByRole("heading")).toHaveText(D);
  await expect(timer(page)).toHaveText(/^0:5\d$/);
  await page.clock.fastForward(45_000);
  await expect(timer(page)).toHaveClass("clock low");
  await shot(page, "2-low", info.project.name);

  const day = await sent(page, () => page.clock.fastForward(20_000));
  expect(day).toEqual({ lasted: 120_000, decided: [["A", "close"]] });
  await expect(heading(page)).toHaveText("Day 2 · Friday");
  await expect(news(page)).toHaveText(
    "Time ran out on day 1. You kept watching anyone you hadn't decided on.",
  );
  await shot(page, "3-time-up", info.project.name);

  // Day 2 waits for the player, and has a full clock.
  await page.clock.fastForward(300_000);
  await startDay(page, 2);
  await expect(news(page)).toHaveCount(0);
  await expect(timer(page)).toHaveText(/^(2:00|1:59)$/);
});

test("coming back after the time is up, the day is over as it stood", async ({ page }) => {
  await page.clock.install();
  await openTheGame(page);
  await startDay(page, 1);
  await decide(page, A, "Report");
  const url = page.url();
  await page.goto("/#/");
  await expect(page.getByRole("heading", { name: "Your cases" })).toBeVisible();
  await page.clock.fastForward(3_600_000);
  const day = await sent(page, () => page.goto(url));
  expect(day).toEqual({ lasted: 120_000, decided: [["A", "report"]] });
  await expect(heading(page)).toHaveText("Day 2 · Friday");
  await expect(page.getByText(`You reported ${A}:`)).toBeVisible();
});

test("a decision made after the time doesn't count, though the timer is late", async ({ page }) => {
  await openTheGame(page);
  await startDay(page, 1);
  await decide(page, A, "Close");
  // The time passes and no timer fires, as in a sleeping tab.
  await page.clock.setSystemTime(Date.now() + 121_000);
  const day = await sent(page, () => decision(page, "Report").click());
  expect(day).toEqual({ lasted: 120_000, decided: [["A", "close"]] });
});

test("a tab left behind sends what the other one decided", async ({ page, context }) => {
  await openTheGame(page);
  await startDay(page, 1);
  const behind = await context.newPage();
  await behind.goto(page.url());
  await expect(client(behind).getByRole("heading")).toHaveText(A);
  await decide(page, A, "Close");
  await decide(page, D, "Report");

  await behind.clock.setSystemTime(Date.now() + 121_000);
  const day = await sent(behind, () => decision(behind, "Keep watching").click());
  expect(day.decided).toEqual([
    ["A", "close"],
    ["D", "report"],
  ]);
});

test("a day finished in time says nothing about the clock", async ({ page }) => {
  await openTheGame(page);
  await startDay(page, 1);
  const day = await sent(page, () => keepTheRest(page, [A, D, B, E]));
  expect(day.lasted).toBeLessThan(120_000);
  await expect(heading(page)).toHaveText("Day 2 · Friday");
  await expect(news(page)).toHaveCount(0);
});
