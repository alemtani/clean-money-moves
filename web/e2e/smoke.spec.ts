import { expect, test } from "@playwright/test";

// C1's smoke test: through the Vite proxy to the real server on the fixture, the app creates a
// player and loads the case list.
test("creates a player and loads the case list", async ({ page }, testInfo) => {
  const playerPosts: string[] = [];
  page.on("request", (r) => {
    if (r.url().endsWith("/api/v1/players") && r.method() === "POST") playerPosts.push(r.url());
  });
  const playerCreated = page.waitForResponse(
    (r) => r.url().endsWith("/api/v1/players") && r.request().method() === "POST",
  );
  await page.goto("/");

  expect((await playerCreated).status()).toBe(201);
  await expect(page.getByRole("listitem")).toContainText([
    "Five on Fixture Street · Your bank: Fixture Bank (United Kingdom)",
  ]);
  const token = await page.evaluate(() => localStorage.getItem("ftml.playerToken"));
  expect(token).toMatch(/^.{20,}$/);
  // React's StrictMode loads the list twice in development; still one player.
  expect(playerPosts).toHaveLength(1);

  await page.screenshot({ path: `test-results/screenshots/case-list-${testInfo.project.name}.png` });
});
