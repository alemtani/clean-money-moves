import { useEffect, useRef } from "react";
import type { Status } from "../api/generated/Status";
import { capitalise, count } from "../format";
import { Term } from "../Term";

export type PlayingStatus = Extract<Status, { state: "playing" }>;

/** The day, how many more clients are `waiting` once it has started, and the reports left, kept at the top of the screen.
 * A new one takes the focus, so the keyboard and a screen reader follow the page to its top. */
export function DayLine({
  status,
  waiting,
  reported = false,
}: {
  status: PlayingStatus;
  waiting?: number;
  /** Whether one of the reports left is used today. */
  reported?: boolean;
}) {
  const day = useRef<HTMLHeadingElement>(null);
  useEffect(() => day.current?.focus({ preventScroll: true }), []);
  return (
    <div className="inline-row day-line">
      <h2 ref={day} tabIndex={-1}>
        Day {status.day} · {capitalise(status.weekday)}
      </h2>
      {waiting !== undefined && (
        <span>{waiting === 0 ? "Nobody else waiting" : `${waiting} more waiting`}</span>
      )}
      <Term word="SAR" text={`${count(status.reports_left - (reported ? 1 : 0), "report")} left`} />
    </div>
  );
}
