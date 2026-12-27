import { describe, expect, it } from "vitest";
import { memoryStorage } from "./memoryStorage";
import { begin, finish, googleApp } from "./signIn";

const HOME = "https://app.example/";
const google = { clientId: "our-app", authUrl: "https://google.example/auth" };

/** Starts a sign-in and returns Google's address with the tab's storage. */
async function started() {
  const store = memoryStorage();
  const url = new URL(await begin(google, HOME, store));
  return { store, query: url.searchParams, url };
}

describe("googleApp", () => {
  it("is none without a client ID", () => {
    expect(googleApp({})).toBeNull();
    expect(googleApp({ VITE_GOOGLE_CLIENT_ID: "" })).toBeNull();
  });

  it("goes to Google unless told otherwise", () => {
    expect(googleApp({ VITE_GOOGLE_CLIENT_ID: "id" })).toEqual({
      clientId: "id",
      authUrl: "https://accounts.google.com/o/oauth2/v2/auth",
    });
    expect(
      googleApp({ VITE_GOOGLE_CLIENT_ID: "id", VITE_GOOGLE_AUTH_URL: "http://stub/" }),
    ).toEqual({ clientId: "id", authUrl: "http://stub/" });
  });
});

describe("begin", () => {
  it("asks Google for a code that comes back to the app", async () => {
    const { url, query } = await started();
    expect(url.origin + url.pathname).toBe("https://google.example/auth");
    expect(query.get("client_id")).toBe("our-app");
    expect(query.get("redirect_uri")).toBe(HOME);
    expect(query.get("response_type")).toBe("code");
    expect(query.get("scope")).toBe("openid email");
    expect(query.get("code_challenge_method")).toBe("S256");
  });

  it("sends a fingerprint of the secret, never the secret", async () => {
    const { store, query, url } = await started();
    const back = finish(`?state=${query.get("state")}&code=c`, HOME, store);
    if (back.kind !== "code") throw new Error(back.kind);
    const verifier = back.request.code_verifier;
    expect(verifier).toMatch(/^[A-Za-z0-9_-]{43}$/);
    expect(url.toString()).not.toContain(verifier);
    const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(verifier));
    expect(query.get("code_challenge")).toBe(Buffer.from(digest).toString("base64url"));
  });

  it("makes a new secret and state each time", async () => {
    const [a, b] = [await started(), await started()];
    expect(a.query.get("state")).not.toBe(b.query.get("state"));
    expect(a.query.get("code_challenge")).not.toBe(b.query.get("code_challenge"));
  });
});

describe("finish", () => {
  it("is nothing on an ordinary visit", () => {
    expect(finish("", HOME, memoryStorage())).toEqual({ kind: "nothing" });
  });

  it("returns the code once", async () => {
    const { store, query } = await started();
    const search = `?state=${query.get("state")}&code=4%2Fabc`;
    expect(finish(search, HOME, store)).toMatchObject({
      kind: "code",
      request: { code: "4/abc", redirect_uri: HOME },
    });
    expect(finish(search, HOME, store).kind).toBe("failed");
  });

  it("refuses a sign-in this tab didn't start", async () => {
    const failed = { kind: "failed", notice: "That sign-in didn't go through, try again." };
    expect(finish("?state=theirs&code=c", HOME, memoryStorage())).toEqual(failed);
    const { store } = await started();
    expect(finish("?state=theirs&code=c", HOME, store)).toEqual(failed);
  });

  it("says nothing when the player cancels at Google", async () => {
    const { store, query } = await started();
    const search = `?state=${query.get("state")}&error=access_denied`;
    expect(finish(search, HOME, store)).toEqual({ kind: "nothing" });
  });

  it("reports any other error from Google", async () => {
    const { store, query } = await started();
    const search = `?state=${query.get("state")}&error=server_error`;
    expect(finish(search, HOME, store).kind).toBe("failed");
  });
});
