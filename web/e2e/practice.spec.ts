import { expect, type Page, test } from "@playwright/test";

// Guided practice (DESIGN.md §6.10) on the fixture with guide.json as its guide: day 2 has 7 steps
// and closes the bakery, day 3 has 4 steps, closes the football club and reports the driving
// school. The score is EXPECTED.md's, "Guided practice": 475. Its own server and app, on this port.
test.use({ baseURL: "http://localhost:5174" });

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({ path: `test-results/screenshots/practice-${name}-${project}.png` });

const coach = (page: Page) => page.getByRole("region", { name: "Guided practice" });
const lit = (page: Page) => page.locator("[data-lit]");

/** The coach is on this step, and the parts lit are these, in page order. */
async function onStep(page: Page, title: string, parts: string[]) {
  await expect(coach(page).getByRole("heading")).toHaveText(title);
  expect(await lit(page).evaluateAll((els) => els.map((e) => e.getAttribute("data-lit")))).toEqual(
    parts,
  );
}

const press = (page: Page, button: string) =>
  coach(page).getByRole("button", { name: button, exact: true }).click();

async function start(page: Page) {
  await page.goto("/");
  await page.getByRole("button", { name: "Start day 2" }).click();
}

/** The lit part shows above the coach, not behind it. */
async function expectInView(page: Page, part: string) {
  const top = async () => (await page.locator(`[data-lit="${part}"]`).first().boundingBox())!.y;
  const coachTop = (await coach(page).boundingBox())!.y;
  await expect.poll(top).toBeGreaterThanOrEqual(0);
  await expect.poll(top).toBeLessThan(coachTop - 40);
}

test("walks through practice to the takeaways", async ({ page }, testInfo) => {
  const project = testInfo.project.name;
  // Each step jumps to its part, so a screenshot never catches the page halfway.
  await page.emulateMedia({ reducedMotion: "reduce" });
  await start(page);
  await onStep(page, "One step at a time", []);
  await expect(coach(page)).toContainText("Step 1 of 7");
  await expect(page.getByRole("button", { name: "End day" })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Give up" })).toHaveCount(0);
  await shot(page, "1-start", project);

  await press(page, "Start");
  await onStep(page, "Start with the card", ["card"]);
  // The card's fold opens with it.
  await expect(page.getByLabel("Expected activity")).toBeVisible();
  await expectInView(page, "card");
  await shot(page, "2-card", project);

  await press(page, "Look at the alert");
  await onStep(page, "Why did it alert?", [
    "alert:above_expected_profile",
    "counted:Morning Flour Co",
  ]);
  // The alert opens, and in it the row it names, down to what the payment was for.
  await expect(page.locator(".alert").getByText("BREAD ORDER")).toBeVisible();
  await expect(page.locator(".client-card details[open]")).toHaveCount(0);
  await expectInView(page, "alert:above_expected_profile");
  await shot(page, "3-alert", project);

  await press(page, "See who got it");
  await onStep(page, "One big payment", ["day:1", "counterparty:Morning Flour Co"]);
  await expectInView(page, "counterparty:Morning Flour Co");
  await shot(page, "4-counterparty", project);

  await press(page, "Look back at day 1");
  await onStep(page, "The same on day 1", ["day:2", "counterparty:Morning Flour Co"]);
  await expect(page.getByText("Looking back at day 1")).toBeVisible();
  await expect(coach(page)).toContainText("Is that enough to close them?");
  await press(page, "Back to day 2");

  // The decision and its reason are filled in; there's nothing to type.
  await onStep(page, "Close the bakery", ["decision"]);
  await expect(page.getByRole("radio", { name: "Close" })).toBeChecked();
  const why = page.getByLabel("Why close");
  await expect(why).toHaveValue("same flour mill, same cash amount daily, matches its card");
  await expect(why).toBeDisabled();
  await expectInView(page, "decision");
  await shot(page, "5-close", project);
  await press(page, "Close");

  await onStep(page, "Two new names", [
    "decision",
    "counterparty:C. Marchetti",
    "counterparty:B. Okonkwo-Hale",
  ]);
  await expect(page.getByRole("tab", { name: "Test Street Bakery · Close" })).toBeVisible();
  await press(page, "Keep watching and end day 2");

  await onStep(page, "Yesterday's burst is over", ["decision", "totals"]);
  await expect(coach(page)).toContainText("Step 1 of 4");
  await expect(page.getByRole("tab", { name: "Test Street Bakery" })).toHaveCount(0);
  await press(page, "Close");
  await press(page, "See the whole shape");
  await onStep(page, "Strangers in, abroad out", ["graph"]);
  await expectInView(page, "graph");
  await shot(page, "6-graph", project);
  await press(page, "See a strong reason");
  await onStep(page, "Report the driving school", ["decision"]);
  await expect(page.getByLabel("Why report")).toHaveValue(
    "one-off senders, then the money sent abroad",
  );
  await shot(page, "7-report", project);
  await press(page, "Report and end day 3");

  await expect(page.getByRole("heading", { name: "You caught the launderer" })).toBeVisible();
  await expect(coach(page)).toHaveCount(0);
  await page.getByRole("link", { name: "See the debrief" }).click();
  await expect(page.getByRole("heading", { name: "Your score: 475" })).toBeVisible();
  const takeaways = page.getByRole("region", { name: "Before you go" });
  await expect(takeaways.getByRole("listitem")).toHaveCount(2);
  await takeaways.scrollIntoViewIfNeeded();
  await shot(page, "8-takeaways", project);
  await expect(page.getByRole("button", { name: "Sign in to play a real case" })).toBeVisible();
  await expect(page.getByRole("link", { name: "Try a real case" })).toHaveCount(0);
  await page.getByRole("button", { name: "Practice again" }).scrollIntoViewIfNeeded();
  await shot(page, "9-what-next", project);

  // Coming back opens the debrief, and practising again starts from the briefing.
  await page.goto("/#/");
  await expect(page.getByRole("heading", { name: "Your score: 475" })).toBeVisible();
  await page.getByRole("button", { name: "Practice again" }).click();
  await page.getByRole("button", { name: "Delete and start over" }).click();
  await page.getByRole("button", { name: "Start day 2" }).click();
  await onStep(page, "One step at a time", []);
});

test("a guest lands in practice, with its briefing and no page before it", async ({
  page,
}, info) => {
  await page.goto("/");
  const briefing = page.getByRole("dialog", { name: "Briefing" });
  await expect(briefing).toBeVisible();
  await shot(page, "0-first-visit", info.project.name);
  await briefing.getByRole("button", { name: "Start day 2" }).click();
  await onStep(page, "One step at a time", []);
  await expect(page.getByRole("button", { name: "Sign in to play" })).toBeVisible();
  // There's no list to go back to.
  await expect(page.getByRole("link", { name: "Your cases" })).toHaveCount(0);
});

test("a second tab opens the same practice", async ({ page, context }) => {
  await start(page);
  const other = await context.newPage();
  await other.goto("/#/");
  await onStep(other, "One step at a time", []);
  expect(new URL(other.url()).hash).toBe(new URL(page.url()).hash);
});

test("practice started in another tab meanwhile opens as it is", async ({ page, context }) => {
  // The first tab reads the list before the second starts practice, and starts it after.
  let release = () => {};
  const started = new Promise<void>((resolve) => (release = resolve));
  await page.route("**/scenarios/*/games", async (route) => {
    await started;
    await route.continue();
  });
  const starting = page.waitForRequest("**/scenarios/*/games");
  await page.goto("/");
  await starting;
  const other = await context.newPage();
  await start(other);
  release();
  await onStep(page, "One step at a time", []);
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("a guest's game that isn't guided has a way to practice", async ({ page }) => {
  // One from before ranked cases needed an account, say. Its view has no steps.
  await page.route("**/api/v1/games/*", async (route) => {
    const response = await route.fetch();
    await route.fulfill({ response, json: { ...(await response.json()), guide: null } });
  });
  await page.goto("/");
  await page.getByRole("button", { name: "Start day 2" }).click();
  await expect(page.getByRole("button", { name: "End day" })).toBeVisible();
  await page.unroute("**/api/v1/games/*");
  await page.getByRole("link", { name: "Guided practice" }).click();
  await onStep(page, "One step at a time", []);
});

test("practice that can't be opened says so, and can be tried again", async ({ page }) => {
  await page.route("**/api/v1/scenarios", (route) => route.abort());
  await page.goto("/");
  await expect(page.getByRole("alert")).toContainText("Couldn't open practice");
  await page.unroute("**/api/v1/scenarios");
  await page.getByRole("button", { name: "Try again" }).click();
  await expect(page.getByRole("dialog", { name: "Briefing" })).toBeVisible();
});

test("a lit part moves on when pressed, and the rest of the page can't be", async ({ page }) => {
  await start(page);
  await press(page, "Start");
  await page.locator('[data-lit="card"]').click({ position: { x: 20, y: 20 } });
  await onStep(page, "Why did it alert?", [
    "alert:above_expected_profile",
    "counted:Morning Flour Co",
  ]);
  await page.locator('[data-lit^="alert"] summary').first().click({ position: { x: 20, y: 10 } });
  await onStep(page, "One big payment", ["day:1", "counterparty:Morning Flour Co"]);

  // The sheet takes a tap on anything dimmed, a tab here.
  const tab = page.getByRole("tab", { name: "Fixture School of Motoring" });
  await tab.scrollIntoViewIfNeeded();
  const box = (await tab.boundingBox())!;
  await page.mouse.click(box.x + 5, box.y + 5);
  await expect(tab).toHaveAttribute("aria-selected", "false");
  // Nor does the keyboard get there.
  await tab.focus();
  await expect(coach(page).getByRole("button")).toBeFocused();

  await page.getByRole("button", { name: "Day 1", exact: true }).click();
  await onStep(page, "The same on day 1", ["day:2", "counterparty:Morning Flour Co"]);
});

test("a refresh starts the day again, and help stays in reach", async ({ page }) => {
  await start(page);
  await press(page, "Start");
  await press(page, "Look at the alert");
  await page.reload();
  await onStep(page, "One step at a time", []);

  await page.getByRole("button", { name: "Help" }).click();
  await expect(page.getByRole("dialog", { name: "Help" })).toBeVisible();
  await page.goBack();
  await onStep(page, "One step at a time", []);
});

test("a day that doesn't get through can be sent again", async ({ page }) => {
  await start(page);
  for (const button of [
    "Start",
    "Look at the alert",
    "See who got it",
    "Look back at day 1",
    "Back to day 2",
    "Close",
  ])
    await press(page, button);
  await page.route("**/actions", (route) => route.abort());
  await press(page, "Keep watching and end day 2");
  await expect(coach(page).getByRole("alert")).toContainText("No connection.");
  await page.unroute("**/actions");
  await press(page, "Try again");
  await onStep(page, "Yesterday's burst is over", ["decision", "totals"]);
});
