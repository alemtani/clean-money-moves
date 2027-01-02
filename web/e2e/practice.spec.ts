import { expect, type Page, test } from "@playwright/test";
import { begin, closeTheBriefing, coach, decideDay1, followDay1, press, pressLit, step } from "./guide";
import { A, client, D, decision, E, heading } from "./turns";

// Guided practice (DESIGN.md §6.10) on the fixture with guide.json as its guide: day 1 closes A, D
// and B and keeps E, day 2 keeps E and closes C, and day 3 reports E and closes A, B and D. The score is EXPECTED.md's,
// "Guided practice": 599. Its own server and app, on this port.
test.use({ baseURL: "http://localhost:5174" });

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({
    path: `test-results/screenshots/practice-${name}-${project}.png`,
    animations: "disabled",
  });

const lit = (page: Page) => page.locator("[data-lit]");

/** The coach is on this step, and the parts lit are these, in page order. */
async function onStep(page: Page, title: string, parts: string[]) {
  await expect(step(page)).toHaveText(title);
  expect(await lit(page).evaluateAll((els) => els.map((e) => e.getAttribute("data-lit")))).toEqual(
    parts,
  );
}

async function start(page: Page) {
  await page.goto("/");
  await begin(page);
}

/** The lit part shows between the day on top and the coach, not behind either. */
async function expectInView(page: Page, part: string) {
  const top = async () => (await page.locator(`[data-lit="${part}"]`).first().boundingBox())!.y;
  const day = (await page.locator(".day-line").boundingBox())!;
  const coachTop = (await coach(page).boundingBox())!.y;
  await expect.poll(top).toBeGreaterThanOrEqual(day.y + day.height);
  await expect.poll(top).toBeLessThan(coachTop - 40);
}

test("walks through practice to the takeaways", async ({ page }, testInfo) => {
  const project = testInfo.project.name;
  // Each step jumps to its part, so a screenshot never catches the page halfway.
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");
  await closeTheBriefing(page);
  // Before the day starts there's nobody to coach on, and no giving up.
  await expect(page.getByText("4 clients are waiting to see you.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Give up" })).toHaveCount(0);
  await expect(page.getByRole("link", { name: "Guided practice" })).toHaveCount(0);
  await shot(page, "1-day-1", project);
  await page.getByRole("button", { name: "Start day 1" }).click();

  await onStep(page, "One step at a time", []);
  await expect(coach(page)).toContainText("Step 1 of 4");
  await expect(decision(page, "Close")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Give up" })).toHaveCount(0);
  await shot(page, "2-start", project);

  await press(page, "Start");
  await onStep(page, "Start with the card", ["card"]);
  await expectInView(page, "card");
  await shot(page, "3-card", project);

  await press(page, "Look at the alert");
  await onStep(page, "Why did it alert?", [
    "alert:above_expected_profile",
    "counted:Morning Flour Co",
  ]);
  // The alert opens, and in it the row it names, down to what the payment was for.
  await expect(page.locator(".alert").getByText("BREAD ORDER")).toBeVisible();
  await expect(coach(page)).toContainText("Does a bakery buy flour?");
  await expectInView(page, "alert:above_expected_profile");
  await shot(page, "4-alert", project);

  // The decision's own button is lit, and the others are off.
  await press(page, "See who got it");
  await onStep(page, "Close the bakery", ["decision"]);
  await expect(coach(page).getByRole("button")).toHaveCount(0);
  await expect(decision(page, "Close")).toBeEnabled();
  await expect(decision(page, "Keep watching")).toBeDisabled();
  await expect(decision(page, "Report")).toBeDisabled();
  await shot(page, "5-close", project);
  await pressLit(page, "Close");

  // The coach goes on to the next client.
  await onStep(page, "The travel agent", ["decision"]);
  await expect(client(page).getByRole("heading")).toHaveText(D);
  await shot(page, "6-next-client", project);
  await pressLit(page, "Close");
  await onStep(page, "One big payment in", ["decision"]);
  await pressLit(page, "Close");
  await onStep(page, "A new name", ["counterparty:A. Pennyworth", "decision"]);
  // Their first step lights a part: the page opens on it, not at its top.
  await expectInView(page, "counterparty:A. Pennyworth");
  await pressLit(page, "Keep watching");

  await page.getByRole("button", { name: "Start day 2" }).click();
  await onStep(page, "Two more new names", [
    "day:1",
    "counterparty:C. Marchetti",
    "counterparty:B. Okonkwo-Hale",
  ]);
  await press(page, "Look back at day 1");
  await onStep(page, "One on day 1", ["day:2", "counterparty:A. Pennyworth"]);
  await expect(page.getByText("Looking back at day 1")).toBeVisible();
  await press(page, "Back to day 2");
  await pressLit(page, "Keep watching");
  await onStep(page, "Four sponsors", ["totals", "decision"]);
  await pressLit(page, "Close");

  await page.getByRole("button", { name: "Start day 3" }).click();
  await press(page, "See the whole shape");
  await onStep(page, "Strangers in, abroad out", ["graph"]);
  await expectInView(page, "graph");
  await shot(page, "7-graph", project);
  await press(page, "Go on");
  await onStep(page, "Report the driving school", ["decision"]);
  await shot(page, "8-report", project);
  await pressLit(page, "Report");
  // The day goes on after the report.
  for (const title of ["The bakery again", "The rent is due", "A school trip"]) {
    await onStep(page, title, ["decision"]);
    await pressLit(page, "Close");
  }

  await expect(heading(page)).toHaveText("You caught the launderer");
  await expect(coach(page)).toHaveCount(0);
  await page.getByRole("link", { name: "See the debrief" }).click();
  await expect(page.getByRole("heading", { name: "Your score: 599" })).toBeVisible();
  const takeaways = page.getByRole("region", { name: "Before you go" });
  await expect(takeaways.getByRole("listitem")).toHaveCount(2);
  await takeaways.scrollIntoViewIfNeeded();
  await shot(page, "9-takeaways", project);
  await expect(page.getByRole("button", { name: "Sign in to play a real case" })).toBeVisible();
  await expect(page.getByRole("link", { name: "Try a real case" })).toHaveCount(0);

  // Coming back opens the debrief, and practising again starts from the briefing.
  await page.goto("/#/");
  await expect(page.getByRole("heading", { name: "Your score: 599" })).toBeVisible();
  await page.getByRole("button", { name: "Practice again" }).click();
  await page.getByRole("button", { name: "Delete and start over" }).click();
  await begin(page);
  await onStep(page, "One step at a time", []);
});

test("a guest lands in practice, with its briefing and no page before it", async ({
  page,
}, info) => {
  await page.goto("/");
  await expect(page.getByRole("dialog", { name: "Briefing" })).toBeVisible();
  await shot(page, "0-first-visit", info.project.name);
  await begin(page);
  await onStep(page, "One step at a time", []);
  await expect(page.getByRole("button", { name: "Sign in to play" })).toBeVisible();
  // There's no list to go back to.
  await expect(page.getByRole("link", { name: "Your cases" })).toHaveCount(0);
});

test("a second tab opens the same practice", async ({ page, context }) => {
  await start(page);
  await onStep(page, "One step at a time", []);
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
  await onStep(other, "One step at a time", []);
  release();
  await onStep(page, "One step at a time", []);
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("a guest's game that isn't guided has a way to practice", async ({ page }) => {
  // One from before ranked cases needed an account, say. Its view has no steps.
  await page.route("**/api/v1/games/**", async (route) => {
    const response = await route.fetch();
    await route.fulfill({ response, json: { ...(await response.json()), guide: null } });
  });
  await start(page);
  await expect(page.getByRole("button", { name: "Give up" })).toBeVisible();
  await page.unrouteAll({ behavior: "wait" });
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

  // The sheet takes a tap on anything dimmed, a fold here, and the keyboard doesn't get there.
  const fold = page.getByRole("button", { name: "Every payment" });
  await fold.scrollIntoViewIfNeeded();
  const box = (await fold.boundingBox())!;
  await page.mouse.click(box.x + 5, box.y + 5);
  await expect(fold).toHaveAttribute("aria-expanded", "false");
  await fold.focus();
  await expect(coach(page).getByRole("button")).toBeFocused();

  await page.locator('[data-lit^="alert"] summary').first().click({ position: { x: 20, y: 10 } });
  await onStep(page, "Close the bakery", ["decision"]);
  // On a decision, the keyboard goes to the one button to press.
  await fold.focus();
  await expect(decision(page, "Close")).toBeFocused();
});

test("on a decision, only its button decides", async ({ page }) => {
  await start(page);
  for (const button of ["Start", "Look at the alert", "See who got it"]) await press(page, button);
  for (const title of ["Close the bakery", "The travel agent", "One big payment in"]) {
    await onStep(page, title, ["decision"]);
    await pressLit(page, "Close");
  }
  await onStep(page, "A new name", ["counterparty:A. Pennyworth", "decision"]);
  await page.locator('[data-lit^="counterparty"] summary').click({ position: { x: 20, y: 10 } });
  await onStep(page, "A new name", ["counterparty:A. Pennyworth", "decision"]);
  await expect(client(page).getByRole("heading")).toHaveText(E);
});

test("a refresh comes back to the client, at their first step, and help stays in reach", async ({ page }) => {
  await start(page);
  await press(page, "Start");
  await press(page, "Look at the alert");
  await page.reload();
  await onStep(page, "One step at a time", []);
  for (const button of ["Start", "Look at the alert", "See who got it"]) await press(page, button);
  await pressLit(page, "Close");
  await page.reload();
  await onStep(page, "The travel agent", ["decision"]);

  await page.getByRole("button", { name: "Help" }).click();
  await expect(page.getByRole("dialog", { name: "Help" })).toBeVisible();
  await page.goBack();
  await onStep(page, "The travel agent", ["decision"]);
});

test("a day of practice that doesn't get through can be sent again", async ({ page }) => {
  await start(page);
  await page.route("**/actions", (route) => route.abort());
  await decideDay1(page);
  await expect(page.getByRole("alert")).toContainText("They're saved on this device");
  await page.unroute("**/actions");
  await page.getByRole("button", { name: "Try now" }).click();
  await expect(heading(page)).toHaveText("Day 2 · Friday");
});

test("practice left between days comes back to the day to start", async ({ page }) => {
  await start(page);
  await followDay1(page);
  await page.goto("/");
  await expect(heading(page)).toHaveText("Day 2 · Friday");
  await page.getByRole("button", { name: "Start day 2" }).click();
  await expect(step(page)).toHaveText("Two more new names");
});

test("there's no clock in practice", async ({ page }) => {
  await page.clock.install();
  await start(page);
  await onStep(page, "One step at a time", []);
  await page.clock.fastForward(600_000);
  await onStep(page, "One step at a time", []);
  await expect(page.getByRole("timer")).toHaveCount(0);
});
