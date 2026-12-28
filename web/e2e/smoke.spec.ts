import { expect, test } from "@playwright/test";

// As a guest, on the server where the fixture is practice.
test.use({ baseURL: "http://localhost:5174" });

// C1's smoke test: through the Vite proxy to the real server on the fixture, the app starts a
// session and opens guided practice.
test("starts a session and opens practice", async ({ page }) => {
  const sessionPosts: string[] = [];
  page.on("request", (r) => {
    if (r.url().endsWith("/api/v1/sessions") && r.method() === "POST") sessionPosts.push(r.url());
  });
  const sessionCreated = page.waitForResponse(
    (r) => r.url().endsWith("/api/v1/sessions") && r.request().method() === "POST",
  );
  await page.goto("/");

  expect((await sessionCreated).status()).toBe(201);
  await expect(page.getByRole("dialog", { name: "Briefing" })).toContainText(
    "Five on Fixture Street",
  );
  const token = await page.evaluate(() => localStorage.getItem("ftml.playerToken"));
  expect(token).toMatch(/^.{20,}$/);
  // React's StrictMode runs effects twice in development; still one session.
  expect(sessionPosts).toHaveLength(1);

});

test("an expired session starts practice again and says why", async ({
  page,
}, info) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Start day 2" }).click();
  // The server forgets a session after 90 days; a token it doesn't know looks the same.
  await page.evaluate(() => localStorage.setItem("ftml.playerToken", "expired"));
  await page.reload();
  await page.getByRole("button", { name: "Start day 2" }).click();
  await expect(page.getByRole("alert")).toHaveText(
    "Your session has expired, so this game is no longer available.",
  );
  await expect(page.getByRole("region", { name: "Guided practice" })).toBeVisible();
  await page.screenshot({
    path: `test-results/screenshots/session-expired-${info.project.name}.png`,
    animations: "disabled",
  });
});
