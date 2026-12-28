// Signing in with Google (DESIGN.md §6.3), the browser's half: OAuth's authorization code flow
// with PKCE. `begin` makes a one-time secret, keeps it in this tab and says where to send the
// player; `finish` picks up what Google sent back. The secret never leaves this browser until the
// code comes back to it, so a sign-in someone else started can't be finished here.
import type { SignInRequest } from "./api/generated/SignInRequest";

const PENDING_KEY = "ftml.signIn";
const AGAIN = "That sign-in didn't go through, try again.";

/** What the tab keeps while the player is at Google. */
interface Pending {
  state: string;
  verifier: string;
}

type Store = Pick<Storage, "getItem" | "setItem" | "removeItem">;

export interface GoogleApp {
  clientId: string;
  authUrl: string;
}

/** The Google app this build signs in with. None leaves out the sign-in button. */
export function googleApp(env: Record<string, unknown>): GoogleApp | null {
  const clientId = env.VITE_GOOGLE_CLIENT_ID;
  if (typeof clientId !== "string" || clientId === "") return null;
  const authUrl = env.VITE_GOOGLE_AUTH_URL;
  return {
    clientId,
    authUrl:
      typeof authUrl === "string" && authUrl !== ""
        ? authUrl
        : "https://accounts.google.com/o/oauth2/v2/auth",
  };
}

function base64url(bytes: Uint8Array): string {
  return btoa(String.fromCharCode(...bytes))
    .replaceAll("+", "-")
    .replaceAll("/", "_")
    .replaceAll("=", "");
}

const random = () => base64url(crypto.getRandomValues(new Uint8Array(32)));

/** Starts a sign-in that comes back to `redirectUri`: Google's address to open. */
export async function begin(app: GoogleApp, redirectUri: string, store: Store): Promise<string> {
  const pending: Pending = { state: random(), verifier: random() };
  store.setItem(PENDING_KEY, JSON.stringify(pending));
  const hash = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(pending.verifier));
  const url = new URL(app.authUrl);
  url.search = new URLSearchParams({
    client_id: app.clientId,
    redirect_uri: redirectUri,
    response_type: "code",
    scope: "openid email",
    state: pending.state,
    code_challenge: base64url(new Uint8Array(hash)),
    code_challenge_method: "S256",
    prompt: "select_account",
  }).toString();
  return url.toString();
}

export type Returned =
  /** An ordinary visit, or the player changed their mind at Google. */
  | { kind: "nothing" }
  | { kind: "code"; request: SignInRequest }
  /** Not a sign-in this tab started, or Google sent an error. */
  | { kind: "failed"; notice: string };

/** What Google sent back in the page's query, if anything. Good for one read. */
export function finish(search: string, redirectUri: string, store: Store): Returned {
  const query = new URLSearchParams(search);
  const state = query.get("state");
  if (state === null) return { kind: "nothing" };
  const stored = store.getItem(PENDING_KEY);
  store.removeItem(PENDING_KEY);
  const pending = stored === null ? null : (JSON.parse(stored) as Pending);
  if (pending?.state !== state) return { kind: "failed", notice: AGAIN };
  if (query.get("error") === "access_denied") return { kind: "nothing" };
  const code = query.get("code");
  if (code === null) return { kind: "failed", notice: AGAIN };
  return {
    kind: "code",
    request: { code, code_verifier: pending.verifier, redirect_uri: redirectUri },
  };
}
