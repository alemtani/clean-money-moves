import { expect, type Page, test } from "@playwright/test";
import { begin, closeTheBriefing, followDay1, step } from "./guide";
import { A, B, D, E, keepTheRest, startDay } from "./turns";

// Signing in with Google (a stub, google-stub.mjs), the account window and signing out
// (DESIGN.md §6.3). Every test uses its own Google accounts, since they share a server: the one
// where the fixture is practice, beside the ranked "Five More on Fixture Street".
test.use({ baseURL: "http://localhost:5174" });

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({
    path: `test-results/screenshots/${name}-${project}.png`,
    animations: "disabled",
  });

const signInButton = (page: Page) => page.getByRole("button", { name: "Sign in to play", exact: true });
const accountButton = (page: Page) => page.getByRole("button", { name: /^analyst-\d+$/ });

async function signIn(page: Page, account: string) {
  // A guest is in practice, whose briefing covers the button on their first visit.
  await expect(page.locator(".case-line")).toBeVisible();
  const briefing = page.getByRole("dialog", { name: "Briefing" });
  if (await briefing.isVisible()) await closeTheBriefing(page);
  await signInButton(page).click();
  await page.getByLabel("Account").fill(account);
  await page.getByRole("button", { name: "Continue" }).click();
  await expect(page.getByRole("heading", { name: "Your cases" })).toBeVisible();
}

const caseLine = (page: Page, title: string) =>
  page.getByRole("listitem").filter({ hasText: title });
const PRACTICE = "Five on Fixture Street";
const RANKED = "Five More on Fixture Street";

/** Follows practice's first day from its briefing, so day 2 is next. */
async function playADay(page: Page) {
  await begin(page);
  await followDay1(page);
}

const expectDay2 = (page: Page) =>
  expect(page.getByRole("button", { name: "Start day 2" })).toBeVisible();

test("a guest's game goes with them into their account, and to another device", async ({
  page,
  browser,
}, info) => {
  const account = `ada-${info.project.name}`;
  await page.goto("/");
  await playADay(page);
  await expect(signInButton(page)).toBeVisible();

  await signIn(page, account);

  await expect(accountButton(page)).toBeVisible();
  await expect(page.getByRole("button", { name: "Resume" })).toBeVisible();
  // The ranked case is open now.
  await expect(caseLine(page, RANKED).getByRole("button", { name: "Start" })).toBeVisible();
  await shot(page, "signed-in", info.project.name);
  // The code is off the address, so a refresh doesn't try it again.
  expect(new URL(page.url()).search).toBe("");
  await page.reload();
  await expect(accountButton(page)).toBeVisible();

  const other = await browser.newContext();
  const laptop = await other.newPage();
  await laptop.goto("/");
  await signIn(laptop, account);
  await laptop.getByRole("button", { name: "Resume" }).click();
  await expectDay2(laptop);
  await other.close();
});

test("signing in keeps the account's own game", async ({ page, browser }, info) => {
  const account = `grace-${info.project.name}`;
  await page.goto("/");
  await signIn(page, account);
  await caseLine(page, PRACTICE).getByRole("button", { name: "Resume" }).click();
  await page.getByRole("button", { name: "Start day 1" }).click();
  await followDay1(page);

  const other = await browser.newContext();
  const laptop = await other.newPage();
  await laptop.goto("/");
  await signIn(laptop, account);
  await laptop.getByRole("button", { name: "Resume" }).click();
  await expectDay2(laptop);
  await other.close();
});

test("the alias can be changed, unless it's taken", async ({ page, browser }, info) => {
  const taken = `Penny-${info.project.name}`;
  await page.goto("/");
  await signIn(page, `penny-${info.project.name}`);
  await accountButton(page).click();
  const alias = page.getByRole("textbox", { name: "Alias" });
  await expect(alias).toHaveValue(/^analyst-\d+$/);
  await alias.fill(taken);
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("status")).toHaveText("Saved.");
  await shot(page, "account", info.project.name);
  await page.getByRole("button", { name: "Close" }).click();
  await expect(page.getByRole("button", { name: taken })).toBeVisible();

  const other = await browser.newContext();
  const second = await other.newPage();
  await second.goto("/");
  await signIn(second, `q-${info.project.name}`);
  await accountButton(second).click();
  await second.getByRole("textbox", { name: "Alias" }).fill(taken.toLowerCase());
  await second.getByRole("button", { name: "Save" }).click();
  await expect(second.getByRole("alert")).toHaveText("That alias is taken.");
  await shot(second, "alias-taken", info.project.name);
  await other.close();
});

test("signing out leaves a guest with no games, and signing in brings them back", async ({
  page,
}, info) => {
  const account = `alan-${info.project.name}`;
  await page.goto("/");
  await playADay(page);
  await signIn(page, account);
  await accountButton(page).click();
  await page.getByRole("button", { name: "Sign out" }).click();

  await expect(signInButton(page)).toBeVisible();
  await begin(page);
  await expect(step(page)).toHaveText("One step at a time");
  await signIn(page, account);
  await page.getByRole("button", { name: "Resume" }).click();
  await expectDay2(page);
});

test("signing in from practice opens the real cases", async ({ page }, info) => {
  await page.goto("/");
  await signIn(page, `mary-${info.project.name}`);
  await expect(page.getByRole("listitem")).toHaveCount(2);
});

test("a case that needs signing in says so", async ({ page, browser }, info) => {
  // Signed out in another tab, this one still shows the ranked case.
  await page.goto("/");
  await signIn(page, `joan-${info.project.name}`);
  const start = caseLine(page, RANKED).getByRole("button", { name: "Start" });
  await expect(start).toBeVisible();
  const guest = await browser.newContext({ baseURL: "http://localhost:5174" });
  const theirs = await guest.newPage();
  await theirs.goto("/");
  await expect(theirs.getByRole("dialog", { name: "Briefing" })).toBeVisible();
  const token = await theirs.evaluate(() => localStorage.getItem("ftml.playerToken")!);
  await page.evaluate((t) => localStorage.setItem("ftml.playerToken", t), token);
  await start.click();
  await expect(page.getByRole("alert")).toHaveText("Couldn't start: Sign in to play this case.");
  await guest.close();
});

test("a session that ends mid-game leaves a guest, who can sign in again", async ({ page }, info) => {
  await page.goto("/");
  await signIn(page, `kay-${info.project.name}`);
  await caseLine(page, RANKED).getByRole("button", { name: "Start" }).click();
  await closeTheBriefing(page);
  await page.evaluate(() => localStorage.setItem("ftml.playerToken", "expired"));
  // The server hears of the day, and so says the session is over, when the day is.
  await startDay(page, 1);
  await keepTheRest(page, [A, D, B, E]);
  await begin(page);
  await expect(page.getByRole("alert")).toHaveText(
    "Your session has expired, so this game is no longer available.",
  );
  await expect(page.getByRole("region", { name: "Guided practice" })).toBeVisible();
  await expect(accountButton(page)).toHaveCount(0);
  await expect(signInButton(page)).toBeVisible();
});

test("cancelling at Google comes back as the same guest", async ({ page }) => {
  await page.goto("/");
  await playADay(page);
  await signInButton(page).click();
  await page.getByRole("button", { name: "Cancel" }).click();
  await expectDay2(page);
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("a sign-in link someone else started is refused", async ({ page }, info) => {
  await page.goto("/?state=theirs&code=theirs");
  await closeTheBriefing(page);
  await expect(page.getByRole("alert")).toHaveText("That sign-in didn't go through, try again.");
  await expect(signInButton(page)).toBeVisible();
  await shot(page, "sign-in-refused", info.project.name);
});

test("the privacy page is a tap away in Help", async ({ page }, info) => {
  await page.goto("/");
  await closeTheBriefing(page);
  await page.getByRole("button", { name: "Help" }).click();
  await page.getByRole("link", { name: "Privacy" }).click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Privacy");
  await shot(page, "privacy", info.project.name);
});
