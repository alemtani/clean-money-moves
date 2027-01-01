import { expect, type Page } from "@playwright/test";

// Playing the fixture one client at a time, as a player does. Who comes to the desk on each day is
// EXPECTED.md's, "The queue": the order below is when everyone is kept.

export const A = "Test Street Bakery";
export const B = "Robin Testwell";
export const C = "Testmoor Athletic FC";
export const D = "Test Travel";
export const E = "Fixture School of Motoring";

const KEPT: Record<number, string[]> = {
  1: [A, D, B, E],
  2: [A, D, E, C],
  3: [A, D, E, B],
  4: [A, D, E],
};
const DAY: Record<number, string> = {
  1: "Day 1 · Thursday",
  2: "Day 2 · Friday",
  3: "Day 3 · Saturday",
  4: "Day 4 · Sunday",
};

export type Decision = "Close" | "Keep watching" | "Report";

/** The day, or the verdict once the game has ended. */
export const heading = (page: Page) => page.getByRole("heading", { level: 2 });
export const news = (page: Page) => page.getByRole("status");
export const client = (page: Page) => page.getByRole("region", { name: "Client", exact: true });
export const decision = (page: Page, name: Decision) =>
  page.getByRole("group", { name: "Your decision" }).getByRole("button", { name });

/** Starts the case and closes its briefing: day 1, before it starts. */
export async function openTheGame(page: Page) {
  await page.goto("/");
  await page.getByRole("button", { name: "Start", exact: true }).click();
  await page.getByRole("dialog", { name: "Briefing" }).getByRole("button", { name: "Start" }).click();
  await expect(heading(page)).toHaveText(DAY[1]!);
}

/** Starts the day, with its first client in front. */
export async function startDay(page: Page, day: number) {
  await expect(heading(page)).toHaveText(DAY[day]!);
  await page.getByRole("button", { name: `Start day ${day}` }).click();
}

/** Decides on `name`, who must be the client in front. */
export async function decide(page: Page, name: string, choice: Decision) {
  await expect(client(page).getByRole("heading")).toHaveText(name);
  await decision(page, choice).click();
}

export async function decideOn(page: Page, choices: [string, Decision][]) {
  for (const [name, choice] of choices) await decide(page, name, choice);
}

/** Keeps everyone still waiting, in this order, which ends the day. */
export async function keepTheRest(page: Page, names: string[]) {
  await decideOn(
    page,
    names.map((name) => [name, "Keep watching"]),
  );
}

/** Keeps everyone until `name` is in front on `day`, from day 1 before it starts. */
export async function playTo(page: Page, day: number, name: string) {
  for (let d = 1; d <= day; d++) {
    await startDay(page, d);
    for (const kept of KEPT[d]!) {
      if (d === day && kept === name) break;
      await decide(page, kept, "Keep watching");
    }
  }
  await expect(client(page).getByRole("heading")).toHaveText(name);
  await expect(heading(page)).toHaveText(DAY[day]!);
}

/** A new game, with `name` in front on `day` and everyone before them kept. */
export async function openAt(page: Page, day: number, name: string) {
  await openTheGame(page);
  await playTo(page, day, name);
}
