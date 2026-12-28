import { useEffect } from "react";
import { checkAgain } from "./checkAgain";

/** Asks again every `ms`, as the server said to, and shows each answer; `null` stops. */
export function useCheckAgain<T>(ms: number | null, ask: () => Promise<T>, show: (value: T) => void) {
  useEffect(() => {
    if (ms !== null) return checkAgain(ms, ask, show);
    // Restarts only when the wait changes; screens are keyed by what they ask for.
  }, [ms]);
}
