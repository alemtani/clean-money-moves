import { expect, type Page, test } from "@playwright/test";

// Signing in with Google (a stub, google-stub.mjs), the account window and signing out
// (DESIGN.md §6.3). Every test uses its own Google accounts, since they share a server.

const shot = (page: Page, name: string, project: string) =>
  page.screenshot({
    path: `test-results/screenshots/${name}-${project}.png`,
    animations: "disabled",
  });

const signInButton = (page: Page) => page.getByRole("button", { name: "Sign in with Google" });
const accountButton = (page: Page) => page.getByRole("button", { name: /^analyst-\d+$/ });

async function signIn(page: Page, account: string) {
  await signInButton(page).click();
  await page.getByLabel("Account").fill(account);
  await page.getByRole("button", { name: "Continue" }).click();
  await expect(page.getByRole("heading", { name: "Your cases" })).toBeVisible();
}

/** Starts the fixture's case and ends its first day, so it's on day 3. */
async function playADay(page: Page) {
  await page.getByRole("button", { name: "Start" }).click();
  await page.getByRole("button", { name: "Start day 2" }).click();
  await page.getByRole("button", { name: "End day" }).click();
  await expect(page.getByRole("heading", { level: 2 })).toHaveText("Day 3 · Saturday");
}

test("a guest's game goes with them into their account, and to another device", async ({
  page,
  browser,
}, info) => {
  const account = `ada-${info.project.name}`;
  await page.goto("/");
  await expect(signInButton(page)).toBeVisible();
  await shot(page, "signed-out", info.project.name);
  await playADay(page);

  await signIn(page, account);

  await expect(accountButton(page)).toBeVisible();
  await expect(page.getByRole("button", { name: "Resume" })).toBeVisible();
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
  await expect(laptop.getByRole("heading", { level: 2 })).toHaveText("Day 3 · Saturday");
  await other.close();
});

test("signing in keeps the account's own game", async ({ page, browser }, info) => {
  const account = `grace-${info.project.name}`;
  await page.goto("/");
  await signIn(page, account);
  await playADay(page);

  const other = await browser.newContext();
  const laptop = await other.newPage();
  await laptop.goto("/");
  await laptop.getByRole("button", { name: "Start" }).click();
  await laptop.getByRole("button", { name: "Start day 2" }).click();
  await signIn(laptop, account);
  await laptop.getByRole("button", { name: "Resume" }).click();
  await expect(laptop.getByRole("heading", { level: 2 })).toHaveText("Day 3 · Saturday");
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
  await signIn(page, account);
  await playADay(page);
  await accountButton(page).click();
  await page.getByRole("button", { name: "Sign out" }).click();

  await expect(signInButton(page)).toBeVisible();
  await expect(page.getByRole("button", { name: "Start" })).toBeVisible();
  await signIn(page, account);
  await expect(page.getByRole("button", { name: "Resume" })).toBeVisible();
});

test("cancelling at Google comes back as the same guest", async ({ page }) => {
  await page.goto("/");
  await playADay(page);
  await signInButton(page).click();
  await page.getByRole("button", { name: "Cancel" }).click();
  await expect(page.getByRole("button", { name: "Resume" })).toBeVisible();
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("a sign-in link someone else started is refused", async ({ page }, info) => {
  await page.goto("/?state=theirs&code=theirs");
  await expect(page.getByRole("alert")).toHaveText("That sign-in didn't go through, try again.");
  await expect(signInButton(page)).toBeVisible();
  await shot(page, "sign-in-refused", info.project.name);
});

test("the privacy page is a tap away in Help", async ({ page }, info) => {
  await page.goto("/");
  await page.getByRole("button", { name: "How to play" }).click();
  await page.getByRole("link", { name: "Privacy" }).click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Privacy");
  await shot(page, "privacy", info.project.name);
});
