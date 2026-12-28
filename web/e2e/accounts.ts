import { createHash, randomUUID } from "node:crypto";
import type { BrowserContext, TestInfo } from "@playwright/test";

// Accounts for the E2E run, signed in through the Google stub (google-stub.mjs) without its page.

const API = "http://localhost:8787/api/v1";
const GOOGLE = "http://127.0.0.1:8789";

/** The tests that need a tester. Each has its own account, since they share a server. */
const TESTER_TESTS = ["over", "cancel", "offline", "gone"] as const;
const testerName = (test: string, project: string) => `tester-${test}-${project}`;

/** The server's `TESTER_EMAILS`. The stub's emails are the account's name at example.com. */
export const testerEmails = TESTER_TESTS.flatMap((test) =>
  ["phone", "desktop"].map((project) => `${testerName(test, project)}@example.com`),
).join(",");

export const tester = (test: (typeof TESTER_TESTS)[number], info: TestInfo) =>
  testerName(test, info.project.name);

/** A new session of the stub's account `name`. */
async function newSession(name: string): Promise<string> {
  const verifier = randomUUID() + randomUUID();
  const redirect_uri = "http://localhost:5173/";
  const query = new URLSearchParams({
    account: name,
    state: "unused",
    redirect_uri,
    code_challenge: createHash("sha256").update(verifier).digest("base64url"),
  });
  const back = await fetch(`${GOOGLE}/choose?${query}`, { redirect: "manual" });
  const code = new URL(back.headers.get("location")!).searchParams.get("code");
  const response = await fetch(`${API}/sessions`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ code, code_verifier: verifier, redirect_uri }),
  });
  if (response.status !== 201) throw new Error(`signing in as ${name}: ${await response.text()}`);
  return ((await response.json()) as { token: string }).token;
}

/** Every page the browser opens from now on is signed in as the stub's account `name`. */
export async function signInAs(context: BrowserContext, name: string) {
  await context.addInitScript(
    (token) => localStorage.setItem("ftml.playerToken", token),
    await newSession(name),
  );
}
