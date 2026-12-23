import { createContext, type ReactNode, useContext, useState } from "react";
import { currentHint, dismiss, type HintId, hintText, type Moment } from "./hints";

const HintContext = createContext<{ current: HintId | null; onDismiss: () => void }>({
  current: null,
  onDismiss: () => {},
});

/** Picks the one hint its screen shows at this `moment`. */
export function Hints({ moment, children }: { moment: Moment; children: ReactNode }) {
  // Dismissals live in browser storage; the count only redraws after one.
  const [, setDismissals] = useState(0);
  const current = currentHint(localStorage, moment);
  const onDismiss = () => {
    if (current !== null) dismiss(localStorage, current);
    setDismissals((n) => n + 1);
  };
  return <HintContext.Provider value={{ current, onDismiss }}>{children}</HintContext.Provider>;
}

/** Where one of these hints goes, beside what it explains. Empty unless it's the one to show. */
export function Hint({ of }: { of: HintId[] }) {
  const { current, onDismiss } = useContext(HintContext);
  if (current === null || !of.includes(current)) return null;
  return (
    <p role="note" className="moment-hint">
      {hintText(current)}{" "}
      <button type="button" className="link" onClick={onDismiss}>
        Got it
      </button>
    </p>
  );
}
