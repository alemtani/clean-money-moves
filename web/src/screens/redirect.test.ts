import { describe, expect, it } from "vitest";
import { ApiFailure, NetworkFailure } from "../api/client";
import { redirectFor } from "./redirect";

describe("redirectFor", () => {
  it("sends a game that's gone (404) to the case list, saying so", () => {
    expect(redirectFor(new ApiFailure(404, "not_found", "not found"), "g_1")).toEqual({
      route: { screen: "cases" },
      notice: "This game no longer exists.",
    });
  });

  it("sends a game whose session has expired (401) to the case list, saying so", () => {
    const error = new ApiFailure(401, "unauthorized", "a valid session token is required");
    expect(redirectFor(error, "g_1")).toEqual({
      route: { screen: "cases" },
      notice: "Your session has expired, so this game is no longer available.",
    });
  });

  it("sends the debrief of a game still playing (409) to the game", () => {
    const error = new ApiFailure(
      409,
      "game_in_progress",
      "the debrief opens once the game has ended",
    );
    expect(redirectFor(error, "g_1")).toEqual({ route: { screen: "game", gameId: "g_1" } });
  });

  it("leaves any other failure to the screen", () => {
    expect(redirectFor(new ApiFailure(500, "internal", "boom"), "g_1")).toBeNull();
    expect(redirectFor(new ApiFailure(409, "game_exists", "exists"), "g_1")).toBeNull();
    expect(redirectFor(new NetworkFailure("offline"), "g_1")).toBeNull();
    expect(redirectFor("odd", "g_1")).toBeNull();
  });
});
