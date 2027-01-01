import { describe, expect, it } from "vitest";
import { parseRoute, routeHash, startHash } from "./route";

describe("parseRoute", () => {
  it("reads the case list, the game and the debrief", () => {
    expect(parseRoute("")).toEqual({ screen: "cases" });
    expect(parseRoute("#/")).toEqual({ screen: "cases" });
    expect(parseRoute("#/games/g_123")).toEqual({ screen: "game", gameId: "g_123" });
    expect(parseRoute("#/games/g_123/debrief")).toEqual({ screen: "debrief", gameId: "g_123" });
  });

  it("sends an unknown hash to the case list", () => {
    expect(parseRoute("#/nowhere")).toEqual({ screen: "cases" });
    expect(parseRoute("#/games/")).toEqual({ screen: "cases" });
    expect(parseRoute("#/games/g_1/feedback")).toEqual({ screen: "cases" });
  });
});

describe("routeHash", () => {
  it("writes each route", () => {
    expect(routeHash({ screen: "cases" })).toBe("#/");
    expect(routeHash({ screen: "game", gameId: "g_123" })).toBe("#/games/g_123");
    expect(routeHash({ screen: "debrief", gameId: "g_123" })).toBe("#/games/g_123/debrief");
  });

  it("round-trips through parseRoute", () => {
    for (const route of [
      { screen: "cases" },
      { screen: "game", gameId: "g_9" },
      { screen: "debrief", gameId: "g_9" },
    ] as const) {
      expect(parseRoute(routeHash(route))).toEqual(route);
    }
  });
});

describe("a briefing link", () => {
  it("opens the game, which the briefing pops up over", () => {
    expect(parseRoute("#/games/g_123/briefing")).toEqual({ screen: "game", gameId: "g_123" });
  });
});

describe("startHash", () => {
  it("restores the last route when the app opens with no hash", () => {
    expect(startHash("", "#/games/g_9/debrief")).toBe("#/games/g_9/debrief");
  });

  it("keeps a hash the app opened with, even the case list", () => {
    expect(startHash("#/", "#/games/g_9")).toBe("#/");
    expect(startHash("#/games/g_1", "#/games/g_9")).toBe("#/games/g_1");
  });

  it("is the case list when nothing was stored", () => {
    expect(startHash("", null)).toBe("");
  });
});
