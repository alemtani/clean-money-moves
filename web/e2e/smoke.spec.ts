import { expect, test } from "@playwright/test";

// As a guest, on the server where the fixture is practice.
test.use({ baseURL: "http://localhost:5174" });

// C1's smoke test: through the Vite proxy to the real server on the fixture, the app starts a
// session and loads the case list.
test("starts a session and loads the case list", async ({ page }, testInfo) => {
  const sessionPosts: string[] = [];
  page.on("request", (r) => {
    if (r.url().endsWith("/api/v1/sessions") && r.method() === "POST") sessionPosts.push(r.url());
  });
  const sessionCreated = page.waitForResponse(
    (r) => r.url().endsWith("/api/v1/sessions") && r.request().method() === "POST",
  );
  await page.goto("/");

  expect((await sessionCreated).status()).toBe(201);
  await expect(page.getByRole("listitem")).toContainText([
    "Five on Fixture Street · Your bank: Fixture Bank (United Kingdom)",
  ]);
  const token = await page.evaluate(() => localStorage.getItem("ftml.playerToken"));
  expect(token).toMatch(/^.{20,}$/);
  // React's StrictMode loads the list twice in development; still one session.
  expect(sessionPosts).toHaveLength(1);

  await page.screenshot({ path: `test-results/screenshots/case-list-${testInfo.project.name}.png` });
});

test("an expired session goes to the case list, says why, and starts over", async ({
  page,
}, info) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Start" }).click();
  await page.getByRole("button", { name: "Start day 2" }).click();
  // The server forgets a session after 90 days; a token it doesn't know looks the same.
  await page.evaluate(() => localStorage.setItem("ftml.playerToken", "expired"));
  await page.reload();
  await expect(page.getByRole("alert")).toHaveText(
    "Your session has expired, so this game is no longer available.",
  );
  await expect(page.getByRole("button", { name: "Start" })).toBeVisible();
  await page.screenshot({
    path: `test-results/screenshots/session-expired-${info.project.name}.png`,
    animations: "disabled",
  });
});
