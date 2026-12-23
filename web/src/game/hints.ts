// The hints that explain something the first time it comes up, one on screen at a time. Which ones
// have been dismissed is kept on the device, for every game. They follow what the player is doing,
// never which client they're looking at.
import type { Choice } from "./decisions";

export type HintId = "card" | "alert" | "cashout" | Choice["kind"];

type Store = Pick<Storage, "getItem" | "setItem">;

const TEXT: Record<HintId, string> = {
  card: "This card is what the client told the bank to expect. Does their money match it?",
  alert: "The bank's software flags unusual activity. Many alerts are false alarms.",
  cashout: "The launderer cashes out on a day nobody can tell you. Don't wait for certainty.",
  edd: "You'll look again tomorrow. Banks call this enhanced due diligence, or EDD.",
  close: "You're saying they're innocent. You'll find out about the client at the end.",
  sar:
    "You're saying they're the launderer. This files a suspicious activity report (SAR). You get " +
    "two, one per day, and hear back the next morning.",
};

export function hintText(hint: HintId): string {
  return TEXT[hint];
}

const key = (hint: HintId) => `ftml.hint.${hint}`;

export function dismissed(store: Store, hint: HintId): boolean {
  return store.getItem(key(hint)) !== null;
}

export function dismiss(store: Store, hint: HintId): void {
  store.setItem(key(hint), "1");
}

/** What's on the player's screen that a hint could explain. */
export interface Moment {
  /** The open client's choice, or none while it's the default nobody picked. */
  choice: Choice["kind"] | null;
  /** Whether a day has ended. */
  dayEnded: boolean;
  /** Whether the open client has an alert. */
  alerted: boolean;
}

/** The one hint to show: the first not dismissed, starting from what the player just did. */
export function currentHint(store: Store, moment: Moment): HintId | null {
  const due: HintId[] = [
    ...(moment.choice !== null ? [moment.choice] : []),
    ...(moment.dayEnded ? (["cashout"] as const) : []),
    "card",
    ...(moment.alerted ? (["alert"] as const) : []),
  ];
  return due.find((hint) => !dismissed(store, hint)) ?? null;
}
