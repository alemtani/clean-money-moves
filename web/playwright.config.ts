import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { defineConfig, devices } from "@playwright/test";

// The real Rust server on the fixture with a fresh SQLite file, behind the Vite dev server's
// proxy (DECISIONS.md, track C). Dev mode is on, for the dev reset's "Discard game". The reasons
// are graded by a stub of the Decisions API (e2e/jev-stub.mjs), never the real Jev, and players sign in
// with a stub of Google (e2e/google-stub.mjs).
const apiPort = "8787";
const jevPort = "8788";
const googlePort = "8789";
const webPort = "5173";
const database = join(mkdtempSync(join(tmpdir(), "ftml-e2e-")), "games.sqlite");

export default defineConfig({
  testDir: "e2e",
  outputDir: "test-results",
  forbidOnly: !!process.env.CI,
  reporter: process.env.CI ? [["list"], ["html", { open: "never" }]] : "list",
  use: {
    baseURL: `http://localhost:${webPort}`,
    video: process.env.CI ? "on" : "off",
  },
  projects: [
    { name: "phone", use: { ...devices["Pixel 7"] } },
    { name: "desktop", use: { ...devices["Desktop Chrome"], deviceScaleFactor: 2 } },
  ],
  webServer: [
    {
      command: "node e2e/jev-stub.mjs",
      env: { JEV_STUB_PORT: jevPort },
      url: `http://127.0.0.1:${jevPort}`,
      reuseExistingServer: false,
    },
    {
      command: "node e2e/google-stub.mjs",
      env: { GOOGLE_STUB_PORT: googlePort },
      url: `http://127.0.0.1:${googlePort}`,
      reuseExistingServer: false,
    },
    {
      command: "cargo run --locked -p server",
      cwd: "..",
      env: {
        SCENARIOS_DIR: "fixtures/scenarios",
        DATABASE_PATH: database,
        PORT: apiPort,
        DEV_MODE: "1",
        JEV_URL: `http://127.0.0.1:${jevPort}/decisions`,
        OPENROUTER_API_KEY: "e2e-stub",
        GOOGLE_CLIENT_ID: "e2e-app",
        GOOGLE_CLIENT_SECRET: "e2e-secret",
        GOOGLE_TOKEN_URL: `http://127.0.0.1:${googlePort}/token`,
      },
      // Unauthenticated, so 401: Playwright counts that as up.
      url: `http://localhost:${apiPort}/api/v1/scenarios`,
      timeout: 300_000,
      reuseExistingServer: false,
    },
    {
      command: `npx vite --port ${webPort} --strictPort`,
      env: {
        API_PORT: apiPort,
        VITE_GOOGLE_CLIENT_ID: "e2e-app",
        VITE_GOOGLE_AUTH_URL: `http://127.0.0.1:${googlePort}/auth`,
      },
      url: `http://localhost:${webPort}`,
      reuseExistingServer: false,
    },
  ],
});
