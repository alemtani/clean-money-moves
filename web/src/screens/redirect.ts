import { ApiFailure } from "../api/client";
import type { GameId } from "../api/generated/GameId";
import type { Route } from "../route";

export interface Redirect {
  route: Route;
  notice?: string;
}

/** Where a failed load or action on this game goes instead of showing an error, if anywhere. */
export function redirectFor(error: unknown, gameId: GameId): Redirect | null {
  if (!(error instanceof ApiFailure)) return null;
  // Deleted to start over, or not this player's.
  if (error.status === 404)
    return { route: { screen: "cases" }, notice: "This game no longer exists." };
  if (error.status === 401)
    return {
      route: { screen: "cases" },
      notice: "Your session has expired, so this game is no longer available.",
    };
  // The debrief of a game still playing.
  if (error.code === "game_in_progress") return { route: { screen: "game", gameId } };
  return null;
}
