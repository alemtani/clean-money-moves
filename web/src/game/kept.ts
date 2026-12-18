import type { GameId } from "../api/generated/GameId";
import type { Choice, Choices } from "./decisions";

/** The browser storage the day's choices are kept in: `localStorage` in the app. */
export type KeptStorage = Pick<Storage, "getItem" | "setItem" | "removeItem">;

/** What's kept for one game: its choices on the view `version` they were made on. Every action
 * moves the version on, so a day's choices never outlive its End day. */
type Kept = { version: number; choices: Choices };

const key = (gameId: GameId) => `ftml.choices.${gameId}`;

/** Keeps the day's choices on the device, in place of the game's earlier ones. */
export function keepChoices(
  storage: KeptStorage,
  gameId: GameId,
  version: number,
  choices: Choices,
): void {
  const kept: Kept = { version, choices };
  storage.setItem(key(gameId), JSON.stringify(kept));
}

/** The choices kept for this game on this version, or none. Anything that isn't a choice is
 * dropped: what's on the device is the player's to edit. */
export function keptChoices(storage: KeptStorage, gameId: GameId, version: number): Choices {
  const kept = read(storage, gameId);
  if (kept === null || kept.version !== version) return {};
  return Object.fromEntries(
    Object.entries(kept.choices).filter(([, choice]) => isChoice(choice)),
  ) as Choices;
}

/** Clears the game's kept choices unless they're for this version: the day they were made on has
 * ended. */
export function forgetOtherDays(storage: KeptStorage, gameId: GameId, version: number): void {
  if (read(storage, gameId)?.version !== version) storage.removeItem(key(gameId));
}

function read(storage: KeptStorage, gameId: GameId): Kept | null {
  const text = storage.getItem(key(gameId));
  if (text === null) return null;
  try {
    const kept: unknown = JSON.parse(text);
    return isKept(kept) ? kept : null;
  } catch {
    return null;
  }
}

function isKept(value: unknown): value is Kept {
  return (
    isObject(value) &&
    typeof value.version === "number" &&
    isObject(value.choices) &&
    !Array.isArray(value.choices)
  );
}

function isChoice(value: unknown): value is Choice {
  if (!isObject(value)) return false;
  if (value.kind === "edd") return true;
  return (value.kind === "close" || value.kind === "sar") && typeof value.reason === "string";
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

