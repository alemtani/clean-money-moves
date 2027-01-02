import { useEffect, useState } from "react";
import { clock } from "./day";

/** When the clock turns amber. */
const LOW_MS = 20_000;

/** The time left of the day, until `endsAt`. */
export function DayClock({ endsAt }: { endsAt: number }) {
  const [now, setNow] = useState(Date.now);
  const left = endsAt - now;
  useEffect(() => {
    if (left <= 0) return;
    // Each tick falls as a second runs out, so the clock never skips one.
    const timer = setTimeout(() => setNow(Date.now()), (left % 1000) + 1);
    return () => clearTimeout(timer);
  }, [left]);
  return (
    <span role="timer" aria-label="Time left today" className={left <= LOW_MS ? "clock low" : "clock"}>
      {clock(left)}
    </span>
  );
}
