import { expect, type Page, test } from "@playwright/test";

// C3: SARs, the verdict screen and the debrief, one test per outcome the M1 app can reach.
// Expected values are worked out by hand from fixtures/scenarios/fixture/EXPECTED.md ("The state
// machine on the fixture") and v1.json: the launderer is C, Fixture School of Motoring; D is
// Testmoor Athletic FC and A is Test Street Bakery; SARs open at the end of day 2; two SARs; the
// verdict lines are the fixture's `answer.verdicts`.

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({
    path: `test-results/screenshots/${name}-${project}.png`,
    fullPage: true,
    animations: "disabled", // rows fade in; capture them settled
  });

const tab = (page: Page, name: string) => page.getByRole("tab", { name });
const card = (page: Page) => page.getByRole("region", { name: "Client" });
const fileSar = (page: Page) => page.getByRole("button", { name: /^File SAR on / });
const heading = (page: Page) => page.getByRole("heading", { level: 2 });
const sars = (page: Page) => page.getByRole("list", { name: "Your SARs" }).getByRole("listitem");
// The verdict screen's line on the SAR that ended the game, the first status on the page.
const endingSar = (page: Page) => page.getByRole("status");

async function playDay1(page: Page) {
  await page.goto("/");
  await page.getByRole("button", { name: "Start" }).click();
  await page.getByRole("button", { name: "Start day 1" }).click();
  await expect(heading(page)).toHaveText("Day 1 · Thursday");
}

async function endDay(page: Page, nextDay: string) {
  await page.getByRole("button", { name: "End day" }).click();
  await expect(heading(page)).toHaveText(nextDay);
}

async function fileSarOn(page: Page, client: string, reason: string | null) {
  await tab(page, client).click();
  await page.getByRole("button", { name: `File SAR on ${client}` }).click();
  if (reason !== null) await page.getByLabel("Why (optional)").fill(reason);
  await page.getByRole("button", { name: "Confirm SAR" }).click();
}

test("caught: a SAR on the launderer at the end of day 2", async ({ page }, info) => {
  await playDay1(page);
  // Day 1 has no SAR candidates, so no client offers File SAR.
  await tab(page, "Fixture School of Motoring").click();
  await expect(card(page)).toContainText("Fixture School of Motoring");
  await expect(fileSar(page)).toHaveCount(0);

  await endDay(page, "Day 2 · Friday");
  await page.getByRole("button", { name: "File SAR on Fixture School of Motoring" }).click();
  await page.getByLabel("Why (optional)").fill("Strangers paying in once, from different banks.");
  await shot(page, "sar-form", info.project.name);
  await page.getByRole("button", { name: "Confirm SAR" }).click();

  await expect(heading(page)).toHaveText("Nicked. [leak:verdict-caught]");
  await expect(endingSar(page)).toHaveText(
    "Your SAR on Fixture School of Motoring came back: they're the launderer.",
  );
  await expect(sars(page)).toHaveCount(1);
  await expect(sars(page).first()).toContainText("Day 2 · Fixture School of Motoring · Right");
  await expect(page.getByRole("button", { name: "End day" })).toHaveCount(0);
  await expect(page.getByRole("table")).toHaveCount(0);
  // Not the last day of play: no near miss.
  await expect(page.getByText("close of business")).toHaveCount(0);
  await shot(page, "verdict-caught", info.project.name);

  await page.getByRole("link", { name: "See the debrief" }).click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Debrief");
  await expect(page.getByText("Caught · ended on day 2")).toBeVisible();
  await expect(page.getByText("The launderer was Fixture School of Motoring.")).toBeVisible();
  await expect(sars(page)).toHaveCount(1);
  await expect(sars(page).first()).toContainText("Day 2 · Fixture School of Motoring · Right");
  await expect(sars(page).first()).toContainText("Strangers paying in once, from different banks.");
  await shot(page, "debrief-caught", info.project.name);

  // The debrief has its own URL: a reload comes back to it.
  await page.reload();
  await expect(page.getByText("Caught · ended on day 2")).toBeVisible();
  await expect(sars(page)).toHaveCount(1);
});

test("caught on the last day (k - 1 = 3): the near miss", async ({ page }, info) => {
  await playDay1(page);
  await endDay(page, "Day 2 · Friday");
  await endDay(page, "Day 3 · Saturday");
  await fileSarOn(page, "Fixture School of Motoring", null);

  await expect(heading(page)).toHaveText("Nicked. [leak:verdict-caught]");
  // The cash-out t36 is at 00:40 on day 4.
  await expect(
    page.getByText(
      "Your SAR went in at close of business on day 3. The last payment was due out at 00:40.",
    ),
  ).toBeVisible();
  await shot(page, "verdict-near-miss", info.project.name);
});

test("out_of_sars: two wrong SARs, with the banner and the cleared client", async ({ page }, info) => {
  await playDay1(page);
  await endDay(page, "Day 2 · Friday");

  // Cancel files nothing.
  await tab(page, "Testmoor Athletic FC").click();
  await page.getByRole("button", { name: "File SAR on Testmoor Athletic FC" }).click();
  await page.getByRole("button", { name: "Cancel" }).click();
  await expect(page.getByRole("button", { name: "Confirm SAR" })).toHaveCount(0);
  await expect(heading(page)).toHaveText("Day 2 · Friday");

  await fileSarOn(page, "Testmoor Athletic FC", null);
  await expect(heading(page)).toHaveText("Day 3 · Saturday");
  await expect(page.getByText("1 SAR left")).toBeVisible();
  await expect(page.getByRole("status")).toHaveText(
    "Testmoor Athletic FC isn't the launderer. They're cleared.",
  );
  // D's tab stays open across the SAR, marked cleared, and offers no second SAR.
  await expect(tab(page, "Testmoor Athletic FC")).toHaveAttribute("aria-selected", "true");
  await expect(tab(page, "Testmoor Athletic FC")).toContainText("Cleared");
  await expect(card(page)).toContainText("Cleared");
  await expect(fileSar(page)).toHaveCount(0);
  // Uncleared clients don't carry the mark.
  await expect(tab(page, "Test Street Bakery")).not.toContainText("Cleared");
  await shot(page, "banner-cleared", info.project.name);

  await fileSarOn(page, "Test Street Bakery", "Lots of cash.");
  await expect(heading(page)).toHaveText("Wrong 'un. [leak:verdict-out-of-sars]");
  await expect(endingSar(page)).toHaveText("Your SAR on Test Street Bakery came back clean.");
  await expect(sars(page)).toHaveCount(2);
  await expect(sars(page).nth(0)).toContainText("Day 2 · Testmoor Athletic FC · Wrong");
  await expect(sars(page).nth(1)).toContainText("Day 3 · Test Street Bakery · Wrong");
  await shot(page, "verdict-out-of-sars", info.project.name);

  await page.getByRole("link", { name: "See the debrief" }).click();
  await expect(page.getByText("Out of SARs · ended on day 3")).toBeVisible();
  await expect(page.getByText("The launderer was Fixture School of Motoring.")).toBeVisible();
  await expect(sars(page)).toHaveCount(2);
  await expect(sars(page).nth(0)).toContainText("Day 2 · Testmoor Athletic FC · Wrong");
  await expect(sars(page).nth(0)).toContainText("No reason given.");
  await expect(sars(page).nth(1)).toContainText("Day 3 · Test Street Bakery · Wrong");
  await expect(sars(page).nth(1)).toContainText("Lots of cash.");
  // Each wrong SAR on a decoy explains it (v1.json's decoys D and A); no other decoy is shown.
  await expect(sars(page).nth(0)).toContainText(
    "Looked suspicious: Many senders in a day means fan-in.Not a red flag here: One day of " +
      "renewals, and the money stayed put. [leak:decoy-D]",
  );
  await expect(sars(page).nth(1)).toContainText(
    "Looked suspicious: Lots of cash means suspicious.Not a red flag here: The same cash payment " +
      "to the same supplier every day. [leak:decoy-A]",
  );
  await expect(page.getByText("Looked suspicious:")).toHaveCount(2);
  await shot(page, "debrief-out-of-sars", info.project.name);
});

test("money_gone: a first, wrong SAR on the last day (k - 1 = 3)", async ({ page }, info) => {
  await playDay1(page);
  await endDay(page, "Day 2 · Friday");
  await endDay(page, "Day 3 · Saturday");
  await expect(page.getByText("2 SARs left")).toBeVisible();

  // No extra day after a wrong SAR on day 3: the cash-out is on day 4.
  await fileSarOn(page, "Testmoor Athletic FC", "Many senders in one day.");
  await expect(heading(page)).toHaveText("Done a runner. [leak:verdict-money-gone]");
  // The morning banner never comes, so the verdict screen says what the SAR found.
  await expect(endingSar(page)).toHaveText("Your SAR on Testmoor Athletic FC came back clean.");
  await expect(sars(page)).toHaveCount(1);
  await expect(sars(page).first()).toContainText("Day 3 · Testmoor Athletic FC · Wrong");
  await expect(sars(page).first()).toContainText("Many senders in one day.");
  await shot(page, "verdict-money-gone-last-day-sar", info.project.name);

  await page.getByRole("link", { name: "See the debrief" }).click();
  await expect(page.getByText("The money's gone · ended on day 3")).toBeVisible();
  await expect(page.getByText("The launderer was Fixture School of Motoring.")).toBeVisible();
  await expect(sars(page)).toHaveCount(1);
  await expect(sars(page).first()).toContainText("Day 3 · Testmoor Athletic FC · Wrong");
  await expect(sars(page).first()).toContainText("Many senders in one day.");
  await shot(page, "debrief-money-gone", info.project.name);
});

test("money_gone: a wrong SAR on day 2, then End day on day 3", async ({ page }, info) => {
  await playDay1(page);
  await endDay(page, "Day 2 · Friday");
  await fileSarOn(page, "Testmoor Athletic FC", null);
  await expect(heading(page)).toHaveText("Day 3 · Saturday");

  await page.getByRole("button", { name: "End day" }).click();
  await expect(heading(page)).toHaveText("Done a runner. [leak:verdict-money-gone]");
  // The SAR's result came on day 3's morning, and End day ended the game, so no line on it.
  await expect(endingSar(page)).toHaveCount(0);
  await expect(sars(page)).toHaveCount(1);
  await expect(sars(page).first()).toContainText("Day 2 · Testmoor Athletic FC · Wrong");
  await expect(sars(page).first()).toContainText("No reason given.");
  await shot(page, "verdict-money-gone-end-day", info.project.name);
});

test("money_gone: no SARs, End day to the end", async ({ page }) => {
  await playDay1(page);
  await endDay(page, "Day 2 · Friday");
  await endDay(page, "Day 3 · Saturday");
  await page.getByRole("button", { name: "End day" }).click();
  await expect(heading(page)).toHaveText("Done a runner. [leak:verdict-money-gone]");
  await expect(endingSar(page)).toHaveCount(0);
  await expect(page.getByText("You filed no SARs.")).toBeVisible();
});

test("the reason box stops at 500 characters", async ({ page }) => {
  await playDay1(page);
  await endDay(page, "Day 2 · Friday");
  await page.getByRole("button", { name: "File SAR on Test Street Bakery" }).click();
  const reason = page.getByLabel("Why (optional)");
  await reason.fill("x".repeat(501));
  await expect(reason).toHaveValue("x".repeat(500));
  await expect(page.getByText("500/500")).toBeVisible();
});
