import type { Page } from "@playwright/test";

// The day's decisions as a player makes them: each open client's card holds Keep watching
// (the default), Close or Report, the last two with a reason; End day sends them all.

export type Kind = "Keep watching" | "Close" | "Report";

/** The reason box for a Close or a Report, under the open client's card. */
export const reasonBox = (page: Page, kind: Exclude<Kind, "Keep watching">) =>
  page.getByLabel(kind === "Report" ? "Why report" : "Why close");

/** The open client's decision radio for `kind`. */
export const choice = (page: Page, client: string, kind: Kind) =>
  page.getByRole("radiogroup", { name: `Decision on ${client}` }).getByRole("radio", { name: kind });

/** Opens `client`'s tab and sets its decision, typing `reason` for a Close or a Report. */
export async function decide(page: Page, client: string, kind: Kind, reason?: string) {
  await page.getByRole("tab", { name: client }).click();
  await choice(page, client, kind).check();
  if (kind !== "Keep watching" && reason !== undefined) await reasonBox(page, kind).fill(reason);
}

/** End day: sends the day's decisions. */
export async function endTheDay(page: Page) {
  await page.getByRole("button", { name: "End day" }).click();
}
