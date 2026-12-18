import type { ClientId } from "../api/generated/ClientId";
import type { Decision } from "../api/generated/Decision";
import type { GameView } from "../api/generated/GameView";

/** One open client's choice for the day: EDD (the default), or a close or SAR with its reason
 * as typed. */
export type Choice = { kind: "edd" } | { kind: "close" | "sar"; reason: string };

export type Choices = Partial<Record<ClientId, Choice>>;

export const EDD: Choice = { kind: "edd" };

/** The longest reason the server takes (DESIGN.md §4). `maxLength` counts UTF-16 units, at least
 * one per character, so the box can't send more than the server's 500 characters. */
export const REASON_MAX = 500;

/** The day's batch: every close and SAR on an open client, in the view's client order. A client on
 * EDD is left out. */
export function batch(view: GameView, choices: Choices): Decision[] {
  return view.clients.flatMap((c) => {
    const choice = choices[c.id];
    if (choice === undefined || choice.kind === "edd") return [];
    return [{ client: c.id, decision: choice.kind, reason: choice.reason }];
  });
}

/** The open clients whose close or SAR has no reason yet (blank or only spaces), in view order. */
export function missingReasons(view: GameView, choices: Choices): ClientId[] {
  return batch(view, choices)
    .filter((d) => d.reason.trim() === "")
    .map((d) => d.client);
}

/** Whether the day closes every open client, which the server refuses: it would end the game
 * with no catch possible. */
export function closesEveryone(view: GameView, choices: Choices): boolean {
  const decided = batch(view, choices);
  return decided.length === view.clients.length && decided.every((d) => d.decision === "close");
}

/** The open client with today's SAR, if one has it: one SAR a day. */
export function sarToday(view: GameView, choices: Choices): ClientId | null {
  return batch(view, choices).find((d) => d.decision === "sar")?.client ?? null;
}
