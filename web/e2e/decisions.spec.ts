import type { Page } from "@playwright/test";
import { expect, test } from "./player";
import { choice, decide, endTheDay, reasonBox } from "./decide";

// The day's decisions (DESIGN.md §2, §6.1): each open client's card holds EDD, Close or SAR, End
// day sends them as one batch, and every outcome's verdict screen and debrief. Expected values are
// worked out by hand from fixtures/scenarios/fixture/EXPECTED.md ("The state machine on the
// fixture") and v1.json: the launderer is E, Fixture School of Motoring; A is Test Street Bakery,
// B is Robin Testwell, C is Testmoor Athletic FC, D is Test Travel; the game opens at the end of
// day 2 and the last day of play is 4 (k = 5); two SARs. Each ending's words are
// DESIGN.md §2.2's.

const E = "Fixture School of Motoring";
const A = "Test Street Bakery";
const B = "Robin Testwell";
const C = "Testmoor Athletic FC";

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({
    path: `test-results/screenshots/${name}-${project}.png`,
    fullPage: true,
    animations: "disabled", // rows fade in; capture them settled
  });

const tab = (page: Page, name: string) => page.getByRole("tab", { name });
const tabs = (page: Page) => page.getByRole("tab");
const heading = (page: Page) => page.getByRole("heading", { level: 2 });
const endDayButton = (page: Page) => page.getByRole("button", { name: "End day" });
const trail = (page: Page) =>
  page.getByRole("list", { name: "The trail", exact: true }).getByRole("listitem");
const others = (page: Page) =>
  page.getByRole("list", { name: "The other four" }).getByRole("listitem");
const sars = (page: Page) => page.getByRole("list", { name: "Your SARs" }).getByRole("listitem");
const resolved = (page: Page) => page.getByRole("list", { name: "Resolved" }).getByRole("listitem");
// The verdict screen's line on the SAR that ended the game, the first status on the page.
const endingSar = (page: Page) => page.getByRole("status");

async function openTheGame(page: Page) {
  await page.goto("/");
  await page.getByRole("button", { name: "Start" }).click();
  await page.getByRole("button", { name: "Start day 2" }).click();
  await expect(heading(page)).toHaveText("Day 2 · Friday");
}

async function endDay(page: Page, nextDay: string) {
  await endTheDay(page);
  await expect(heading(page)).toHaveText(nextDay);
}

test("caught: a SAR on the launderer and a close, the same night", async ({ page }, info) => {
  await openTheGame(page);
  // Every client starts on EDD.
  await tab(page, A).click();
  await expect(choice(page, A, "Keep watching")).toBeChecked();
  await expect(page.getByText("You'll keep watching everyone tonight.")).toBeVisible();

  await decide(page, A, "Close", "Same supplier, same amounts, both days.");
  await decide(page, E, "Report", "Strangers paying in once, from different banks.");
  await expect(page.getByText(`Tonight: close ${A}, report ${E}.`)).toBeVisible();
  // The tabs say what each client will get.
  await expect(tab(page, A)).toContainText("· Close");
  await expect(tab(page, E)).toContainText("· Report");
  await shot(page, "decisions-day-2", info.project.name);
  await endTheDay(page);

  await expect(heading(page)).toHaveText("You caught the launderer");
  await expect(page.getByText("Your report went in before the money got away.")).toBeVisible();
  await expect(endingSar(page)).toHaveText(`Your SAR on ${E} came back: they're the launderer.`);
  await expect(sars(page)).toHaveCount(1);
  await expect(sars(page).first()).toContainText(`Day 2 · ${E} · Right`);
  await expect(resolved(page)).toHaveCount(1);
  await expect(resolved(page).first()).toContainText(`Day 2 · ${A}`);
  await expect(resolved(page).first()).toContainText("Same supplier, same amounts, both days.");
  await expect(endDayButton(page)).toHaveCount(0);
  // Not the last day of play: no near miss.
  await expect(page.getByText("close of business")).toHaveCount(0);
  await shot(page, "verdict-caught", info.project.name);

  await page.getByRole("link", { name: "See the debrief" }).click();
  await expect(trail(page).last()).toContainText(
    `You reported ${E}. Caught.“Strangers paying in once, from different banks.”`,
  );
  await expect(others(page).first()).toContainText(
    `${A}You closed this case on day 2.“Same supplier, same amounts, both days.”`,
  );
});

test("caught on the last day (k - 1 = 4): the near miss", async ({ page }, info) => {
  await openTheGame(page);
  await endDay(page, "Day 3 · Saturday");
  await endDay(page, "Day 4 · Sunday");
  await decide(page, E, "Report", "Money in from strangers, out abroad.");
  await endTheDay(page);

  await expect(heading(page)).toHaveText("You caught the launderer");
  // The cash-out t36 is at 00:50 on day 5.
  await expect(
    page.getByText(
      "Your SAR went in at close of business on day 4. The last payment was due out at 00:50.",
    ),
  ).toBeVisible();
  await shot(page, "verdict-near-miss", info.project.name);
});

test("closed_launderer: closing E says nothing until the game ends", async ({ page }, info) => {
  await openTheGame(page);
  await endDay(page, "Day 3 · Saturday");
  await decide(page, E, "Close", "Lesson fees, nothing more.");
  // A close reveals nothing: the game goes on to day 4 as after any close.
  await endDay(page, "Day 4 · Sunday");
  await expect(tabs(page)).toHaveCount(4);
  await expect(resolved(page).first()).toContainText(`Day 3 · ${E}`);
  await expect(page.getByRole("status")).toHaveCount(0);
  await shot(page, "closed-launderer-plays-on", info.project.name);
  await endTheDay(page);

  await expect(heading(page)).toHaveText("You cleared the launderer");
  await expect(page.getByText("You closed their case without a report, and the money got away.")).toBeVisible();
  // No SAR ended it, so no line on one.
  await expect(endingSar(page)).toHaveCount(0);
  await expect(page.getByText("You filed no SARs.")).toBeVisible();
  await expect(resolved(page)).toHaveCount(1);
  await expect(resolved(page).first()).toContainText(`Day 3 · ${E}`);
  await shot(page, "verdict-closed-launderer", info.project.name);

  await page.getByRole("link", { name: "See the debrief" }).click();
  await expect(page.getByText(`It was ${E}.`)).toBeVisible();
  // Closed on day 3, the first with enough evidence, though the game ran to day 4.
  await expect(trail(page).last()).toContainText("You could have reported it here.");
  await expect(trail(page).last()).toContainText(`You closed ${E}, and the money got away.`);
  await expect(page.getByRole("list", { name: `After you closed ${E}` })).toContainText("Day 4");
  await shot(page, "debrief-closed-launderer", info.project.name);
});

test("a day can't close every open client", async ({ page }, info) => {
  await openTheGame(page);
  for (const client of [A, B, C, "Test Travel", E]) await decide(page, client, "Close", "Done.");
  await expect(endDayButton(page)).toBeDisabled();
  await expect(page.getByText("You can't close every client")).toBeVisible();
  await shot(page, "closes-everyone", info.project.name);
  // A SAR on one of them instead: End day is back.
  await decide(page, C, "Report", "Gate money straight back out.");
  await expect(endDayButton(page)).toBeEnabled();
  await expect(page.getByText("You can't close every client")).toHaveCount(0);
});

test("a close takes the client off the tabs into the resolved list", async ({ page }, info) => {
  await openTheGame(page);
  await expect(tabs(page)).toHaveCount(5);
  await decide(page, B, "Close", "Salary in, rent out, as the card says.");
  await endDay(page, "Day 3 · Saturday");

  await expect(tabs(page)).toHaveCount(4);
  await expect(tab(page, B)).toHaveCount(0);
  await expect(resolved(page)).toHaveCount(1);
  await expect(resolved(page).first()).toContainText(`Day 2 · ${B}`);
  await expect(resolved(page).first()).toContainText("Salary in, rent out, as the card says.");
  // A close has no result to tell: no morning banner, both SARs left.
  await expect(page.getByRole("status")).toHaveCount(0);
  await expect(page.getByText("2 reports left")).toBeVisible();
  // The day's choices start over: every open client is on EDD.
  await expect(page.getByText("You'll keep watching everyone tonight.")).toBeVisible();
  await shot(page, "resolved-closed", info.project.name);
});

test("out_of_sars: two wrong SARs, with the banner and the cleared client", async ({ page }, info) => {
  await openTheGame(page);

  // A Close or SAR needs a reason before the day can end.
  await decide(page, C, "Report");
  await expect(endDayButton(page)).toBeDisabled();
  await expect(page.getByText(`Add a reason for ${C} to end the day.`)).toBeVisible();
  // One SAR a day: another client can't get one too.
  await tab(page, A).click();
  await expect(choice(page, A, "Report")).toBeDisabled();
  await expect(page.getByText(`One report per day: today's is on ${C}.`)).toBeVisible();
  await shot(page, "one-sar-a-day", info.project.name);
  // Spaces aren't a reason.
  await tab(page, C).click();
  await reasonBox(page, "Report").fill("   ");
  await expect(endDayButton(page)).toBeDisabled();
  await reasonBox(page, "Report").fill("Many senders in one day.");
  await endDay(page, "Day 3 · Saturday");

  await expect(page.getByText("1 report left")).toBeVisible();
  await expect(page.getByRole("status")).toHaveText(`Your SAR on ${C} came back clean.`);
  await expect(tab(page, C)).toHaveCount(0);
  await expect(resolved(page).first()).toContainText(`Day 2 · ${C}`);
  await shot(page, "banner-cleared", info.project.name);

  await decide(page, A, "Report", "Lots of cash.");
  await endTheDay(page);
  await expect(heading(page)).toHaveText("You're out of reports");
  await expect(page.getByText("Both went to innocent clients, and the launderer got away.")).toBeVisible();
  await expect(endingSar(page)).toHaveText(`Your SAR on ${A} came back clean.`);
  await expect(sars(page)).toHaveCount(2);
  await expect(sars(page).nth(0)).toContainText(`Day 2 · ${C} · Wrong`);
  await expect(sars(page).nth(1)).toContainText(`Day 3 · ${A} · Wrong`);
  await shot(page, "verdict-out-of-sars", info.project.name);

  await page.getByRole("link", { name: "See the debrief" }).click();
  await expect(trail(page).last()).toContainText("You kept watching.");
  await expect(page.getByRole("list", { name: "After your last report" })).toBeVisible();
  // C is third of the other four, after A and B.
  await expect(others(page).nth(2)).toContainText(
    `${C}You reported this client on day 2, and they were innocent.“Many senders in one day.”` +
      "The right reason: Four local businesses paid box renewals",
  );
});

test("money_gone: a first, wrong SAR on the last day (k - 1 = 4)", async ({ page }, info) => {
  await openTheGame(page);
  await endDay(page, "Day 3 · Saturday");
  await endDay(page, "Day 4 · Sunday");
  await expect(page.getByText("2 reports left")).toBeVisible();

  // No extra day after a wrong SAR on day 4: the cash-out is on day 5.
  await decide(page, C, "Report", "Many senders in one day.");
  await endTheDay(page);
  await expect(heading(page)).toHaveText("The money's gone");
  await expect(page.getByText("The launderer cashed out before you reported them.")).toBeVisible();
  // The morning banner never comes, so the verdict screen says what the SAR found.
  await expect(endingSar(page)).toHaveText(`Your SAR on ${C} came back clean.`);
  await expect(sars(page).first()).toContainText(`Day 4 · ${C} · Wrong`);
  await shot(page, "verdict-money-gone", info.project.name);

  await page.getByRole("link", { name: "See the debrief" }).click();
  await expect(page.getByText(`It was ${E}.`)).toBeVisible();
  await expect(trail(page)).toHaveCount(4);
  await expect(page.getByRole("list", { name: "After your last day" })).toContainText("Day 5");
  await shot(page, "debrief-money-gone", info.project.name);
});

test("money_gone: every client on EDD to the end", async ({ page }) => {
  await openTheGame(page);
  await endDay(page, "Day 3 · Saturday");
  await endDay(page, "Day 4 · Sunday");
  await endTheDay(page);
  await expect(heading(page)).toHaveText("The money's gone");
  await expect(endingSar(page)).toHaveCount(0);
  await expect(page.getByText("You filed no SARs.")).toBeVisible();
});

test("the reason box stops at 500 characters, and is kept between Close and SAR", async ({
  page,
}) => {
  await openTheGame(page);
  await decide(page, A, "Close");
  await reasonBox(page, "Close").fill("x".repeat(501));
  await expect(reasonBox(page, "Close")).toHaveValue("x".repeat(500));
  await expect(page.getByText("500/500")).toBeVisible();
  await choice(page, A, "Report").check();
  await expect(reasonBox(page, "Report")).toHaveValue("x".repeat(500));
  // Back to EDD: no reason box, and End day sends nothing for A.
  await choice(page, A, "Keep watching").check();
  await expect(page.getByLabel(/^Why /)).toHaveCount(0);
  await expect(page.getByText("You'll keep watching everyone tonight.")).toBeVisible();
});
