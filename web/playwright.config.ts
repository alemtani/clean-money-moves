import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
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
const temp = mkdtempSync(join(tmpdir(), "ftml-e2e-"));

// A second server and app, where the fixture is guided practice (e2e/practice.spec.ts).
const practiceApiPort = "8790";
const practiceWebPort = "5174";
const practiceScenarios = join(temp, "practice");

/** `fixture/v1.json` with `guide.json` as its guide, as the only case in `practiceScenarios`. */
function writePracticeCase() {
  const fixture = new URL("../fixtures/scenarios/fixture/", import.meta.url);
  const read = (name: string) => JSON.parse(readFileSync(new URL(name, fixture), "utf8"));
  const practice = read("v1.json");
  practice.answer.guide = read("guide.json");
  mkdirSync(join(practiceScenarios, "fixture"), { recursive: true });
  writeFileSync(join(practiceScenarios, "fixture", "v1.json"), JSON.stringify(practice));
}
writePracticeCase();

/** The Rust server on `scenarios`. */
const server = (port: string, scenarios: string, database: string) => ({
  command: "cargo run --locked -p server",
  cwd: "..",
  env: {
    SCENARIOS_DIR: scenarios,
    DATABASE_PATH: join(temp, database),
    PORT: port,
    DEV_MODE: "1",
    JEV_URL: `http://127.0.0.1:${jevPort}/decisions`,
    OPENROUTER_API_KEY: "e2e-stub",
    GOOGLE_CLIENT_ID: "e2e-app",
    GOOGLE_CLIENT_SECRET: "e2e-secret",
    GOOGLE_TOKEN_URL: `http://127.0.0.1:${googlePort}/token`,
  },
  // Unauthenticated, so 401: Playwright counts that as up.
  url: `http://localhost:${port}/api/v1/scenarios`,
  timeout: 300_000,
  reuseExistingServer: false,
});

/** The app on the server at `apiPort`. */
const app = (port: string, apiPort: string) => ({
  command: `npx vite --port ${port} --strictPort`,
  env: {
    API_PORT: apiPort,
    VITE_GOOGLE_CLIENT_ID: "e2e-app",
    VITE_GOOGLE_AUTH_URL: `http://127.0.0.1:${googlePort}/auth`,
  },
  url: `http://localhost:${port}`,
  reuseExistingServer: false,
});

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
    server(apiPort, "fixtures/scenarios", "games.sqlite"),
    app(webPort, apiPort),
    server(practiceApiPort, practiceScenarios, "practice.sqlite"),
    app(practiceWebPort, practiceApiPort),
  ],
});
