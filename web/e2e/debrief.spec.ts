import { expect, type Page, test } from "@playwright/test";

// The deterministic debrief (PRD §3.6), after catching the launderer at the end of day 2.
// Expected values are worked out by hand from fixtures/scenarios/fixture/EXPECTED.md and v1.json:
// the launderer is E, Fixture School of Motoring; the cash-out is t36 at 00:50 on day 5; E's
// transactions through day 5 are t04, t05, t14, t15, t16, t21, t22, t25, t29, t30, t33 and t36,
// of which t05, t15, t16, t21, t22, t29, t30 and t36 are laundering. A right SAR explains no decoys: a decoy is
// explained only under a wrong SAR on it (sars.spec.ts).

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({
    path: `test-results/screenshots/${name}-${project}.png`,
    fullPage: true,
    animations: "disabled", // rows fade in; capture them settled
  });

const rows = (page: Page) => page.getByRole("table", { name: "Transactions" }).locator("tbody tr");

async function catchEOnDay2(page: Page) {
  await page.goto("/");
  await page.getByRole("button", { name: "Start" }).click();
  await page.getByRole("button", { name: "Start day 2" }).click();
  await expect(page.getByRole("heading", { level: 2 })).toHaveText("Day 2 · Friday");
  await page.getByRole("tab", { name: "Fixture School of Motoring" }).click();
  await page.getByRole("button", { name: "File SAR on Fixture School of Motoring" }).click();
  await page.getByLabel("Why (optional)").fill("Strangers paying in once.");
  await page.getByRole("button", { name: "Confirm SAR" }).click();
  await expect(page.getByRole("heading", { level: 2 })).toHaveText("Nicked. [leak:verdict-caught]");
  await page.getByRole("link", { name: "See the debrief" }).click();
}

test("the debrief reveals the launderer, the pattern and what you could have seen", async ({
  page,
}, info) => {
  await catchEOnDay2(page);
  await expect(page.getByText("Caught · ended on day 2")).toBeVisible();
  await expect(
    page.getByText(
      "The launderer was Fixture School of Motoring. The last payment went out at 00:50 on day 5.",
    ),
  ).toBeVisible();

  // The typology's text is shown on request.
  const typology = page.getByText(/^Gather-scatter: money is gathered/);
  await expect(typology).toBeHidden();
  await page.getByText("The pattern: gather-scatter").click();
  await expect(typology).toBeVisible();

  await expect(page.getByRole("heading", { name: "What Fixture School of Motoring was doing" }))
    .toBeVisible();
  await expect(page.getByRole("list", { name: "What changed" }).getByRole("listitem"))
    .toHaveCount(2);

  const walkthrough = page.getByRole("list", { name: "The money timeline" });
  await expect(walkthrough.getByRole("listitem")).toHaveCount(5);
  await expect(walkthrough.getByRole("listitem").last()).toHaveText(
    "Day 5: Cash-out: pounds go to a new recipient at 00:50. [leak:walkthrough-5]",
  );

  const sars = page.getByRole("list", { name: "Your SARs" }).getByRole("listitem");
  await expect(sars).toHaveCount(1);
  await expect(sars.first()).toContainText("Day 2 · Fixture School of Motoring · Right");
  await expect(sars.first()).toContainText("“Strangers paying in once.”");

  await expect(page.getByText("Looked suspicious:")).toHaveCount(0);

  // E's history runs to the cash-out, day 5 first and in time order within a day (t36 on day 5,
  // then t29 at 00:30 and t30 at 00:40 on day 4), with the laundering rows marked.
  await expect(rows(page)).toHaveCount(12);
  await expect(rows(page).nth(0)).toContainText(
    "500:50Fixture School of MotoringNorthern Car Exports Test",
  );
  await expect(rows(page).nth(2)).toContainText(
    "400:40Fixture School of MotoringLiberty Instructor Academy Test",
  );
  await expect(rows(page).filter({ hasText: "Laundering" })).toHaveCount(8);
  await expect(page.locator("tr.laundering")).toHaveCount(8);
  await shot(page, "debrief-caught", info.project.name);
});

// The debrief's table of the launderer's transactions fits its panel too: no sideways scroll,
// and every amount shown lies inside it.
test("the debrief's transactions fit their panel", async ({ page }) => {
  await catchEOnDay2(page);
  const scroller = page.locator(".raw-scroll");
  await expect(scroller.locator("tbody tr").first()).toBeVisible();
  expect(await scroller.evaluate((e) => e.scrollWidth - e.clientWidth)).toBe(0);
  const box = (await scroller.boundingBox())!;
  for (const cell of await scroller.locator("td.amount:visible").all()) {
    const at = (await cell.boundingBox())!;
    expect(at.x + at.width, (await cell.textContent()) ?? "").toBeLessThanOrEqual(box.x + box.width);
  }
});
