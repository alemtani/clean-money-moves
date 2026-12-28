import { describe, expect, it } from "vitest";
import { ApiFailure, NetworkFailure, createApiClient, type ClientOptions } from "./client";
import type { Action } from "./generated/Action";
import type { GameView } from "./generated/GameView";
import { memoryStorage } from "../memoryStorage";

// The client passes views through untouched, so a view here only needs the fields it reads.
function view(version: number, gameId = "g-1"): GameView {
  return { game_id: gameId, version } as unknown as GameView;
}

type Reply = { status: number; body?: unknown } | "network-error";

interface Call {
  method: string;
  path: string;
  headers: Record<string, string>;
  body: unknown;
}

/** A stubbed `fetch` that answers each request with the next reply and records what was sent. */
function stubServer(replies: Reply[]) {
  const calls: Call[] = [];
  const fetch = async (input: RequestInfo | URL, init: RequestInit = {}) => {
    const headers = Object.fromEntries(new Headers(init.headers).entries());
    calls.push({
      method: init.method ?? "GET",
      path: String(input),
      headers,
      body: init.body === undefined ? undefined : JSON.parse(String(init.body)),
    });
    const reply = replies.shift();
    if (reply === undefined) throw new Error(`unexpected request ${String(input)}`);
    if (reply === "network-error") throw new TypeError("Failed to fetch");
    const body = reply.body === undefined ? null : JSON.stringify(reply.body);
    return new Response(body, { status: reply.status });
  };
  return { fetch: fetch as typeof globalThis.fetch, calls };
}

const TOKEN_KEY = "ftml.playerToken";
const session = { status: 201, body: { token: "tok-1" } };
const cases = { status: 200, body: { cases: [] } };

function client(replies: Reply[], options: Partial<ClientOptions> = {}) {
  const server = stubServer(replies);
  const storage = memoryStorage({ [TOKEN_KEY]: "tok-1" });
  let keys = 0;
  const api = createApiClient({
    fetch: server.fetch,
    storage,
    newKey: () => `key-${++keys}`,
    retryDelayMs: () => 0,
    ...options,
  });
  return { api, calls: server.calls, storage };
}

function apiError(code: string, extra: object = {}) {
  return { code, message: `${code} message`, game_id: null, current_view: null, ...extra };
}

const unauthorized = { status: 401, body: apiError("unauthorized") };

describe("session token", () => {
  it("creates a session once, stores the token and sends it as a bearer token", async () => {
    const { api, calls, storage } = client([session, cases, cases], { storage: memoryStorage() });

    await api.listCases();
    await api.listCases();

    expect(calls.map((c) => `${c.method} ${c.path}`)).toEqual([
      "POST /api/v1/sessions",
      "GET /api/v1/scenarios",
      "GET /api/v1/scenarios",
    ]);
    expect(calls[0]?.headers.authorization).toBeUndefined();
    expect(calls[1]?.headers.authorization).toBe("Bearer tok-1");
    expect(calls[2]?.headers.authorization).toBe("Bearer tok-1");
    expect(storage.getItem(TOKEN_KEY)).toBe("tok-1");
  });

  it("creates only one session when the first calls run at the same time", async () => {
    const { api, calls } = client([session, cases, cases], { storage: memoryStorage() });

    await Promise.all([api.listCases(), api.listCases()]);

    expect(calls.filter((c) => c.path === "/api/v1/sessions")).toHaveLength(1);
  });

  it("reuses a stored token without creating a session", async () => {
    const storage = memoryStorage({ [TOKEN_KEY]: "stored" });
    const { api, calls } = client([cases], { storage });

    await api.listCases();

    expect(calls).toHaveLength(1);
    expect(calls[0]?.headers.authorization).toBe("Bearer stored");
  });

  it("loads the case list with a new session when the stored one has expired", async () => {
    const storage = memoryStorage({ [TOKEN_KEY]: "stale" });
    const { api, calls } = client([unauthorized, session, cases], { storage });

    expect(await api.listCases()).toEqual({ cases: [] });

    expect(calls.map((c) => c.path)).toEqual([
      "/api/v1/scenarios",
      "/api/v1/sessions",
      "/api/v1/scenarios",
    ]);
    expect(calls[2]?.headers.authorization).toBe("Bearer tok-1");
    expect(storage.getItem(TOKEN_KEY)).toBe("tok-1");
  });

  it("asks for a new session only once, then reports the failure", async () => {
    const { api, calls } = client([unauthorized, session, unauthorized]);

    await expect(api.listCases()).rejects.toMatchObject({ status: 401, code: "unauthorized" });
    expect(calls).toHaveLength(3);
  });

  it("forgets an expired token when a game can't be read, and reports it", async () => {
    const { api, storage } = client([unauthorized]);

    await expect(api.getGame("g-7")).rejects.toMatchObject({ status: 401 });
    expect(storage.getItem(TOKEN_KEY)).toBeNull();
  });

  it("keeps a token another tab stored while this request was out", async () => {
    const storage = memoryStorage({ [TOKEN_KEY]: "stale" });
    const api = createApiClient({
      storage,
      fetch: async () => {
        storage.setItem(TOKEN_KEY, "from-another-tab");
        return new Response(JSON.stringify(unauthorized.body), { status: 401 });
      },
    });

    await expect(api.getGame("g-7")).rejects.toMatchObject({ status: 401 });
    expect(storage.getItem(TOKEN_KEY)).toBe("from-another-tab");
  });
});

describe("signing in and out", () => {
  const request = { code: "c", code_verifier: "v", redirect_uri: "https://app.example/" };
  const signedIn = { status: 201, body: { token: "tok-2" } };

  it("sends the code from the session held, then uses the new one", async () => {
    const { api, calls, storage } = client([signedIn, cases]);

    await api.signIn(request);
    await api.listCases();

    expect(calls[0]).toMatchObject({ method: "POST", path: "/api/v1/sessions", body: request });
    expect(calls[0]?.headers.authorization).toBe("Bearer tok-1");
    expect(storage.getItem(TOKEN_KEY)).toBe("tok-2");
    expect(calls[1]?.headers.authorization).toBe("Bearer tok-2");
  });

  it("signs in without a session, making no guest first", async () => {
    const { api, calls } = client([signedIn], { storage: memoryStorage() });

    await api.signIn(request);

    expect(calls).toHaveLength(1);
    expect(calls[0]?.headers.authorization).toBeUndefined();
  });

  it("keeps the guest session when the sign-in fails", async () => {
    const { api, storage } = client([{ status: 400, body: apiError("sign_in_refused") }]);

    await expect(api.signIn(request)).rejects.toMatchObject({ code: "sign_in_refused" });
    expect(storage.getItem(TOKEN_KEY)).toBe("tok-1");
  });

  it("signs out by ending the session, and forgets it", async () => {
    const { api, calls, storage } = client([{ status: 204 }]);

    await api.signOut();

    expect(calls[0]).toMatchObject({ method: "DELETE", path: "/api/v1/sessions/current" });
    expect(storage.getItem(TOKEN_KEY)).toBeNull();
  });

  it("signs out of a session that has already expired", async () => {
    const { api, storage } = client([unauthorized]);

    await api.signOut();

    expect(storage.getItem(TOKEN_KEY)).toBeNull();
  });

  it("keeps the session when signing out fails", async () => {
    const { api, storage } = client([{ status: 500, body: apiError("internal") }]);

    await expect(api.signOut()).rejects.toMatchObject({ status: 500 });
    expect(storage.getItem(TOKEN_KEY)).toBe("tok-1");
  });
});

describe("the account", () => {
  it("is the signed-in player's", async () => {
    const { api } = client([{ status: 200, body: { alias: "ada" } }]);
    expect(await api.getAccount()).toEqual({ alias: "ada" });
  });

  it("is none for a guest or an expired session", async () => {
    const { api } = client([{ status: 404, body: apiError("not_found") }, unauthorized]);
    expect(await api.getAccount()).toBeNull();
    expect(await api.getAccount()).toBeNull();
  });

  it("is none without a session, asking nothing", async () => {
    const { api, calls } = client([], { storage: memoryStorage() });
    expect(await api.getAccount()).toBeNull();
    expect(calls).toHaveLength(0);
  });

  it("changes its alias, or says why not", async () => {
    const { api, calls } = client([
      { status: 200, body: { alias: "grace" } },
      { status: 409, body: apiError("alias_taken") },
      { status: 400, body: apiError("bad_request") },
    ]);
    expect(await api.changeAlias("grace")).toEqual({ kind: "changed", alias: "grace" });
    expect(await api.changeAlias("ada")).toEqual({
      kind: "refused",
      reason: "alias_taken message",
    });
    expect(await api.changeAlias("x")).toEqual({ kind: "refused", reason: "bad_request message" });
    expect(calls[0]).toMatchObject({
      method: "PATCH",
      path: "/api/v1/account",
      body: { alias: "grace" },
    });
  });
});

describe("reads", () => {
  it("returns the case list", async () => {
    const list = { cases: [{ scenario_id: "fixture", title: "Five on Fixture Street" }] };
    const { api } = client([{ status: 200, body: list }]);

    expect(await api.listCases()).toEqual(list);
  });

  it("reads a game by ID", async () => {
    const { api, calls } = client([{ status: 200, body: view(4, "g-7") }]);

    expect(await api.getGame("g-7")).toEqual(view(4, "g-7"));
    expect(calls[0]?.path).toBe("/api/v1/games/g-7");
  });

  it("throws the error body's status, code and message", async () => {
    const { api } = client([{ status: 404, body: apiError("not_found") }]);

    const failure = await api.getGame("g-x").catch((e: unknown) => e);
    expect(failure).toBeInstanceOf(ApiFailure);
    expect(failure).toMatchObject({ status: 404, code: "not_found", message: "not_found message" });
  });


  it("throws the status when an error has no JSON body", async () => {
    const { api } = client([{ status: 502 }]);

    await expect(api.listCases()).rejects.toMatchObject({ status: 502, code: "internal" });
  });
});

describe("the debrief", () => {
  it("reads an ended game's debrief", async () => {
    const body = { game_id: "g-7", outcome: "caught", last_day: 2, launderer: "C", others: [] };
    const { api, calls } = client([{ status: 200, body }]);

    expect(await api.getDebrief("g-7")).toEqual(body);
    expect(calls[0]).toMatchObject({ method: "GET", path: "/api/v1/games/g-7/debrief" });
    expect(calls[0]?.headers.authorization).toBe("Bearer tok-1");
  });

  it("throws the 409 while the game is playing", async () => {
    const { api } = client([{ status: 409, body: apiError("game_in_progress") }]);

    await expect(api.getDebrief("g-7")).rejects.toMatchObject({
      status: 409,
      code: "game_in_progress",
    });
  });
});

describe("discarding a game (dev mode)", () => {
  it("sends DELETE for the game and resolves on 204", async () => {
    const { api, calls } = client([{ status: 204 }]);

    await expect(api.discardGame("g-7")).resolves.toBeUndefined();
    expect(calls[0]).toMatchObject({ method: "DELETE", path: "/api/v1/games/g-7" });
    expect(calls[0]?.headers.authorization).toBe("Bearer tok-1");
  });

  it("throws the 404 when the route or the game isn't there", async () => {
    const { api } = client([{ status: 404, body: apiError("not_found") }]);

    await expect(api.discardGame("g-7")).rejects.toMatchObject({
      status: 404,
      code: "not_found",
    });
  });
});

describe("starting a game", () => {
  it("returns the new game's ID and view on 201", async () => {
    const { api, calls } = client([{ status: 201, body: { game_id: "g-1", view: view(0) } }]);

    expect(await api.startGame("fixture")).toEqual({
      kind: "started",
      gameId: "g-1",
      view: view(0),
    });
    expect(`${calls[0]?.method} ${calls[0]?.path}`).toBe("POST /api/v1/scenarios/fixture/games");
  });

  it("returns the existing game's ID on 409", async () => {
    const { api } = client([{ status: 409, body: apiError("game_exists", { game_id: "g-old" }) }]);

    expect(await api.startGame("fixture")).toEqual({ kind: "exists", gameId: "g-old" });
  });
});

describe("actions", () => {
  it("sends If-Match with the view's version and a fresh Idempotency-Key", async () => {
    const { api, calls } = client([{ status: 200, body: view(4) }]);

    const result = await api.submit(api.intend(view(3), { type: "end_day", decisions: [] }));

    expect(result).toEqual({ kind: "applied", view: view(4) });
    expect(calls[0]).toMatchObject({
      method: "POST",
      path: "/api/v1/games/g-1/actions",
      body: { type: "end_day", decisions: [] },
    });
    expect(calls[0]?.headers["if-match"]).toBe('"v3"');
    expect(calls[0]?.headers["idempotency-key"]).toBe("key-1");
    expect(calls[0]?.headers["content-type"]).toBe("application/json");
    expect(calls[0]?.headers.authorization).toBe("Bearer tok-1");
  });

  it("makes a new key for each intent", async () => {
    const { api, calls } = client([
      { status: 200, body: view(4) },
      { status: 200, body: view(5) },
    ]);

    await api.submit(api.intend(view(3), { type: "end_day", decisions: [] }));
    await api.submit(api.intend(view(4), { type: "end_day", decisions: [] }));

    expect(calls.map((c) => c.headers["idempotency-key"])).toEqual(["key-1", "key-2"]);
    expect(calls.map((c) => c.headers["if-match"])).toEqual(['"v3"', '"v4"']);
  });

  it("retries a network failure with the same key and version", async () => {
    const { api, calls } = client(["network-error", "network-error", { status: 200, body: view(4) }]);
    const sar: Action = {
      type: "end_day",
      decisions: [{ client: "D", decision: "sar", reason: "fan-in" }],
    };

    const result = await api.submit(api.intend(view(3), sar));

    expect(result).toEqual({ kind: "applied", view: view(4) });
    expect(calls).toHaveLength(3);
    expect(calls.map((c) => c.headers["idempotency-key"])).toEqual(["key-1", "key-1", "key-1"]);
    expect(calls.map((c) => c.headers["if-match"])).toEqual(['"v3"', '"v3"', '"v3"']);
    expect(calls.map((c) => c.body)).toEqual([sar, sar, sar]);
  });

  it("gives up after the retries, and resubmitting the intent reuses its key", async () => {
    const { api, calls } = client(
      ["network-error", "network-error", "network-error", { status: 200, body: view(4) }],
      { retries: 2 },
    );
    const intent = api.intend(view(3), { type: "end_day", decisions: [] });

    await expect(api.submit(intent)).rejects.toBeInstanceOf(NetworkFailure);
    expect(calls).toHaveLength(3);

    expect(await api.submit(intent)).toEqual({ kind: "applied", view: view(4) });
    expect(calls.map((c) => c.headers["idempotency-key"])).toEqual([
      "key-1",
      "key-1",
      "key-1",
      "key-1",
    ]);
  });

  it("does not retry a server error", async () => {
    const { api, calls } = client([{ status: 500, body: apiError("internal") }]);

    await expect(api.submit(api.intend(view(3), { type: "end_day", decisions: [] }))).rejects.toMatchObject({
      status: 500,
      code: "internal",
    });
    expect(calls).toHaveLength(1);
  });

  it("returns the current view from a 412", async () => {
    const { api } = client([
      { status: 412, body: apiError("version_mismatch", { current_view: view(5) }) },
    ]);

    expect(await api.submit(api.intend(view(3), { type: "end_day", decisions: [] }))).toEqual({
      kind: "stale",
      view: view(5),
    });
  });

  it("returns the reason from a 422", async () => {
    const reason = "only one SAR can be filed a day";
    const { api } = client([{ status: 422, body: { ...apiError("illegal_action"), message: reason } }]);

    const sars: Action = {
      type: "end_day",
      decisions: [
        { client: "A", decision: "sar", reason: "cash" },
        { client: "B", decision: "sar", reason: "envelope" },
      ],
    };
    expect(await api.submit(api.intend(view(0), sars))).toEqual({ kind: "refused", reason });
  });
});
