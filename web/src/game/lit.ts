import { createContext, useContext } from "react";
import type { GuideStep } from "../api/generated/GuideStep";
import type { Light } from "../api/generated/Light";

/** What marks an element as lit: `data-lit` holds the part's name. */
export type Lit = { "data-lit"?: string };

/** The names of the parts lit now. None in a ranked case. */
export const LitContext = createContext<readonly string[]>([]);

/** Marks an element that shows a part of the page guided practice can light. */
export function useLit(): (part: string) => Lit {
  const parts = useContext(LitContext);
  return (part) => (parts.includes(part) ? { "data-lit": part } : {});
}

export const isLit = (lit: Lit) => lit["data-lit"] !== undefined;

/** The parts a step lights, in its order. A counterparty lit with an alert is the row in the alert's
 * own list. A step that decides lights the decision last. */
export function litParts(step: GuideStep): string[] {
  const alerted = step.light.some((light) => light.part === "alert");
  const parts = step.light.map((light) =>
    alerted && light.part === "counterparty" ? `counted:${light.name}` : partName(light),
  );
  return step.decision === null ? parts : [...parts, "decision"];
}

function partName(light: Light): string {
  switch (light.part) {
    case "alert":
      return `alert:${light.rule}`;
    case "counterparty":
      return `counterparty:${light.name}`;
    case "day":
      return `day:${light.day}`;
    default:
      return light.part;
  }
}
