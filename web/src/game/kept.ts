import type { GameId } from "../api/generated/GameId";
import type { Choices } from "./decisions";

export type KeptStorage = Pick<Storage, "getItem" | "setItem" | "removeItem">;

export function keepChoices(_s: KeptStorage, _g: GameId, _v: number, _c: Choices): void {}

export function keptChoices(_s: KeptStorage, _g: GameId, _v: number): Choices {
  return {};
}

export function forgetOtherDays(_s: KeptStorage, _g: GameId, _v: number): void {}
