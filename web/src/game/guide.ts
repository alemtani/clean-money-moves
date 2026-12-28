import type { ClientId } from "../api/generated/ClientId";
import type { GuideStep } from "../api/generated/GuideStep";
import type { Choices } from "./decisions";

/** Whose tab is open at step `at`: the step's client, or else the last one before it. */
export function openClient(steps: GuideStep[], at: number): ClientId | undefined {
  const named = steps.slice(0, at + 1).flatMap((s) => (s.client === null ? [] : [s.client]));
  return named.at(-1);
}

/** The decisions made by step `at`, its own included. */
export function choicesBy(steps: GuideStep[], at: number): Choices {
  return Object.fromEntries(
    steps
      .slice(0, at + 1)
      .flatMap((s) => (s.client !== null && s.decision !== null ? [[s.client, s.decision]] : [])),
  );
}
