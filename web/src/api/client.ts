// The API client every screen goes through (DESIGN.md §6.3–6.4). It holds the session token,
// adds the headers each request needs, and turns the responses a screen acts on into results.
import type { Account } from "./generated/Account";
import type { Action } from "./generated/Action";
import type { ApiError } from "./generated/ApiError";
import type { CaseList } from "./generated/CaseList";
import type { CreateSessionResponse } from "./generated/CreateSessionResponse";
import type { DebriefView } from "./generated/DebriefView";
import type { ErrorCode } from "./generated/ErrorCode";
import type { GameId } from "./generated/GameId";
import type { GameView } from "./generated/GameView";
import type { ScenarioId } from "./generated/ScenarioId";
import type { SignInRequest } from "./generated/SignInRequest";
import type { StartGameResponse } from "./generated/StartGameResponse";

export interface ClientOptions {
  fetch?: typeof fetch;
  storage?: Pick<Storage, "getItem" | "setItem" | "removeItem">;
  /** Makes an `Idempotency-Key`. */
  newKey?: () => string;
  /** How many times `submit` retries a request that got no response. */
  retries?: number;
  retryDelayMs?: (attempt: number) => number;
}

/** One player intent: an action pinned to the version it was made on, with its own key. */
export interface Intent {
  readonly gameId: GameId;
  readonly action: Action;
  readonly ifMatch: string;
  readonly idempotencyKey: string;
}

export type StartResult =
  | { kind: "started"; gameId: GameId; view: GameView }
  /** `409`: the player already has a game on this scenario. */
  | { kind: "exists"; gameId: GameId };

export type ActionResult =
  | { kind: "applied"; view: GameView }
  /** `412`: the game moved on (another tab, a double tap). Redraw from this view. */
  | { kind: "stale"; view: GameView }
  /** `422`: the rules refused the action, for this reason. */
  | { kind: "refused"; reason: string };

export type AliasResult =
  | { kind: "changed"; alias: string }
  /** Taken, or not a valid alias, for this reason. */
  | { kind: "refused"; reason: string };

export interface ApiClient {
  /** Finishes a sign-in. The session held now, if any, ends, and its games go to the account. */
  signIn(request: SignInRequest): Promise<void>;
  /** Ends this session. The next call starts a guest's. */
  signOut(): Promise<void>;
  /** The signed-in player's account, or none for a guest. */
  getAccount(): Promise<Account | null>;
  changeAlias(alias: string): Promise<AliasResult>;
  listCases(): Promise<CaseList>;
  startGame(scenarioId: ScenarioId): Promise<StartResult>;
  getGame(gameId: GameId): Promise<GameView>;
  /** An ended game's debrief. A game still playing is a `409` (`game_in_progress`). */
  getDebrief(gameId: GameId): Promise<DebriefView>;
  /** The dev reset: discards the game, so its case can be started again. Only a server in
   * dev mode has the route (`CaseList.dev_mode`); otherwise it's a `404`. */
  discardGame(gameId: GameId): Promise<void>;
  intend(view: GameView, action: Action): Intent;
  /** Sends the intent, retrying with the same key if no response came back. Submitting the
   * same intent again later (a "Try again" button) also reuses its key. */
  submit(intent: Intent): Promise<ActionResult>;
}

/** An error response other than the ones a result carries. */
export class ApiFailure extends Error {
  constructor(
    readonly status: number,
    readonly code: ErrorCode,
    message: string,
  ) {
    super(message);
  }
}

/** No response came back, after every retry. The intent can be submitted again. */
export class NetworkFailure extends Error {}

/** The key's old name stays, so nobody loses the token they have. */
const TOKEN_KEY = "ftml.playerToken";
const BASE = "/api/v1";

export function createApiClient(options: ClientOptions = {}): ApiClient {
  const doFetch = options.fetch ?? ((...args) => globalThis.fetch(...args));
  const storage = options.storage ?? globalThis.localStorage;
  const newKey = options.newKey ?? (() => crypto.randomUUID());
  const retries = options.retries ?? 2;
  const retryDelayMs = options.retryDelayMs ?? ((attempt) => 500 * 2 ** attempt);
  let creating: Promise<string> | null = null;

  function token(): Promise<string> {
    const stored = storage.getItem(TOKEN_KEY);
    if (stored !== null) return Promise.resolve(stored);
    // Shared, so calls made before the first session exists create only one.
    creating ??= createSession().finally(() => (creating = null));
    return creating;
  }

  async function createSession(): Promise<string> {
    const response = await doFetch(`${BASE}/sessions`, { method: "POST" });
    if (!response.ok) throw await failure(response);
    const { token } = (await response.json()) as CreateSessionResponse;
    storage.setItem(TOKEN_KEY, token);
    return token;
  }

  /** An authorized request. A `401` means the token's session is unknown or has expired: forget
   * it, unless another tab has stored a newer one meanwhile. */
  async function send(path: string, init: RequestInit = {}): Promise<Response> {
    const headers = new Headers(init.headers);
    const sent = await token();
    headers.set("Authorization", `Bearer ${sent}`);
    const response = await doFetch(`${BASE}${path}`, { ...init, headers });
    if (response.status === 401 && storage.getItem(TOKEN_KEY) === sent) {
      storage.removeItem(TOKEN_KEY);
    }
    return response;
  }

  async function postWithRetries(intent: Intent): Promise<Response> {
    for (let attempt = 0; ; attempt++) {
      try {
        return await send(`/games/${intent.gameId}/actions`, {
          method: "POST",
          headers: {
            "Content-Type": "application/json",
            "If-Match": intent.ifMatch,
            "Idempotency-Key": intent.idempotencyKey,
          },
          body: JSON.stringify(intent.action),
        });
      } catch (error) {
        if (attempt >= retries) throw new NetworkFailure(String(error));
        await new Promise((resolve) => setTimeout(resolve, retryDelayMs(attempt)));
      }
    }
  }

  return {
    async signIn(request) {
      const headers = new Headers({ "Content-Type": "application/json" });
      const held = storage.getItem(TOKEN_KEY);
      if (held !== null) headers.set("Authorization", `Bearer ${held}`);
      const response = await doFetch(`${BASE}/sessions`, {
        method: "POST",
        headers,
        body: JSON.stringify(request),
      });
      const { token } = (await ok(response)) as CreateSessionResponse;
      storage.setItem(TOKEN_KEY, token);
    },

    async signOut() {
      const response = await send("/sessions/current", { method: "DELETE" });
      // A `401` had no session left to end.
      if (!response.ok && response.status !== 401) throw await failure(response);
      storage.removeItem(TOKEN_KEY);
    },

    async getAccount() {
      // Without a session there's no account, and no need to start one to ask.
      if (storage.getItem(TOKEN_KEY) === null) return null;
      const response = await send("/account");
      if (response.status === 404 || response.status === 401) return null;
      return (await ok(response)) as Account;
    },

    async changeAlias(alias) {
      const response = await send("/account", {
        method: "PATCH",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ alias }),
      });
      if (response.status === 400 || response.status === 409)
        return { kind: "refused", reason: (await errorBody(response)).message };
      return { kind: "changed", alias: ((await ok(response)) as Account).alias };
    },

    async listCases() {
      const response = await send("/scenarios");
      // An expired session starts over as a new one, instead of an error on the first screen.
      return (await ok(response.status === 401 ? await send("/scenarios") : response)) as CaseList;
    },

    async startGame(scenarioId) {
      const response = await send(`/scenarios/${scenarioId}/games`, { method: "POST" });
      if (response.status === 409) {
        const error = await errorBody(response);
        if (error.game_id !== null) return { kind: "exists", gameId: error.game_id };
        throw failureFrom(response, error);
      }
      const { game_id, view } = (await ok(response)) as StartGameResponse;
      return { kind: "started", gameId: game_id, view };
    },

    async getGame(gameId) {
      return (await ok(await send(`/games/${gameId}`))) as GameView;
    },

    async getDebrief(gameId) {
      return (await ok(await send(`/games/${gameId}/debrief`))) as DebriefView;
    },

    async discardGame(gameId) {
      const response = await send(`/games/${gameId}`, { method: "DELETE" });
      if (!response.ok) throw await failure(response);
    },

    intend(view, action) {
      return {
        gameId: view.game_id,
        action,
        ifMatch: `"v${view.version}"`,
        idempotencyKey: newKey(),
      };
    },

    async submit(intent) {
      const response = await postWithRetries(intent);
      switch (response.status) {
        case 412: {
          const error = await errorBody(response);
          if (error.current_view !== null) return { kind: "stale", view: error.current_view };
          throw failureFrom(response, error);
        }
        case 422:
          return { kind: "refused", reason: (await errorBody(response)).message };
        default:
          return { kind: "applied", view: (await ok(response)) as GameView };
      }
    },
  };
}

/** The body of a `2xx` response, or the error it carries. */
async function ok(response: Response): Promise<unknown> {
  if (!response.ok) throw await failure(response);
  return response.json();
}

async function failure(response: Response): Promise<ApiFailure> {
  return failureFrom(response, await errorBody(response));
}

/** A body that isn't an `ApiError` (a proxy's error page, say) keeps only the status. */
async function errorBody(response: Response): Promise<ApiError> {
  try {
    return (await response.json()) as ApiError;
  } catch {
    const message = `HTTP ${response.status}`;
    return { code: "internal", message, game_id: null, current_view: null };
  }
}

function failureFrom(response: Response, error: ApiError): ApiFailure {
  return new ApiFailure(response.status, error.code, error.message);
}
