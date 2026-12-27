// Which screen is showing, kept in the URL hash so a refresh comes back to it, and in local
// storage so a cold reopen (no hash) does too.
import { useEffect, useState } from "react";
import type { ClientId } from "./api/generated/ClientId";
import type { GameId } from "./api/generated/GameId";

export type Route =
  | { screen: "cases" }
  /** `client` is the open tab; none is the first. */
  | { screen: "game"; gameId: GameId; client?: ClientId }
  | { screen: "debrief"; gameId: GameId };

export interface GoOptions {
  /** Replace the current history entry rather than add one. */
  replace?: boolean;
  /** Shown on the next screen, until the route changes again. */
  notice?: string;
}

export type Go = (route: Route, options?: GoOptions) => void;

/** An unknown hash is the case list. */
export function parseRoute(hash: string): Route {
  const match = /^#\/games\/([^/]+)(?:\/(briefing|debrief)|\/clients\/([^/]+))?$/.exec(hash);
  if (match === null) return { screen: "cases" };
  const gameId = match[1]!;
  // A `/briefing` link opens the game: the briefing is a pop-up over it.
  if (match[2] === "debrief") return { screen: "debrief", gameId };
  return match[3] === undefined
    ? { screen: "game", gameId }
    : { screen: "game", gameId, client: match[3] };
}

export function routeHash(route: Route): string {
  switch (route.screen) {
    case "cases":
      return "#/";
    case "game":
      return route.client === undefined
        ? `#/games/${route.gameId}`
        : `#/games/${route.gameId}/clients/${route.client}`;
    case "debrief":
      return `#/games/${route.gameId}/debrief`;
  }
}

/** The hash to open on: the stored last route when the app opens with none. */
export function startHash(hash: string, stored: string | null): string {
  return hash === "" && stored !== null ? stored : hash;
}

const LAST_ROUTE_KEY = "ftml.lastRoute";

/** The route a hash names, stored as the one to restore on a cold open. */
function remember(hash: string): Route {
  const route = parseRoute(hash);
  localStorage.setItem(LAST_ROUTE_KEY, routeHash(route));
  return route;
}

/** The current route (opening with `firstNotice`), the notice the last `go` left for it, and a way to go to another one. */
export function useRoute(firstNotice: string | null = null): { route: Route; notice: string | null; go: Go } {
  const [state, setState] = useState(() => {
    const hash = startHash(location.hash, localStorage.getItem(LAST_ROUTE_KEY));
    if (hash !== location.hash) history.replaceState(null, "", hash);
    return { route: remember(hash), notice: firstNotice };
  });
  // Back, Forward and links: no notice.
  useEffect(() => {
    const onChange = () => setState({ route: remember(location.hash), notice: null });
    addEventListener("hashchange", onChange);
    return () => removeEventListener("hashchange", onChange);
  }, []);
  // `pushState` and `replaceState` fire no `hashchange`, so the state is set here.
  const go: Go = (next, options = {}) => {
    const hash = routeHash(next);
    if (hash !== location.hash)
      history[options.replace ? "replaceState" : "pushState"](null, "", hash);
    setState({ route: remember(hash), notice: options.notice ?? null });
  };
  return { ...state, go };
}
