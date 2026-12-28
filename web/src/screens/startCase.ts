import { api } from "../api";
import type { ScenarioId } from "../api/generated/ScenarioId";
import type { Overlay } from "../overlay";
import type { Go, GoOptions } from "../route";

/** Starts the case and opens its game. A new game opens with its briefing over its first day; if
 * one already exists (started in another tab, say), it opens as it is. */
export async function startCase(
  scenario: ScenarioId,
  onOpen: Go,
  openOverlay: (overlay: Overlay) => void,
  options?: GoOptions,
) {
  const result = await api.startGame(scenario);
  onOpen({ screen: "game", gameId: result.gameId }, options);
  if (result.kind === "started") openOverlay("briefing");
}
