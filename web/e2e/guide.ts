import type { Page } from "@playwright/test";
import { decision, type Decision } from "./turns";

// Following guided practice on the fixture, with guide.json as its guide (EXPECTED.md, "Guided
// practice"). The fixture's queue and the guide's decisions bring day 1's clients in as A, D, B, E.

export const coach = (page: Page) => page.getByRole("region", { name: "Guided practice" });
export const step = (page: Page) => coach(page).getByRole("heading");

/** A button of the coach's, or the lit decision. */
export const press = (page: Page, button: string) =>
  coach(page).getByRole("button", { name: button, exact: true }).click();
export const pressLit = (page: Page, name: Decision) => decision(page, name).click();

/** Closes the briefing, which opens practice. */
export const closeTheBriefing = (page: Page) =>
  page.getByRole("dialog", { name: "Briefing" }).getByRole("button", { name: "Start" }).click();

/** From the briefing to the first step. */
export async function begin(page: Page) {
  await closeTheBriefing(page);
  await page.getByRole("button", { name: "Start day 1" }).click();
}

/** Every step of day 1, to its last decision. */
export async function decideDay1(page: Page) {
  for (const button of ["Start", "Look at the alert", "See who got it"]) await press(page, button);
  for (const [title, choice] of [
    ["Close the bakery", "Close"],
    ["The travel agent", "Close"],
    ["One big payment in", "Close"],
    ["A new name", "Keep watching"],
  ] as const) {
    await step(page).filter({ hasText: title }).waitFor();
    await pressLit(page, choice);
  }
}

/** Day 1, from its first step to day 2 before it starts. */
export async function followDay1(page: Page) {
  await decideDay1(page);
  await page.getByRole("button", { name: "Start day 2" }).waitFor();
}
