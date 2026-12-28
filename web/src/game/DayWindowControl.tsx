import type { DayInfo } from "../api/generated/DayInfo";
import { capitalise } from "../format";
import { useLit } from "./lit";

/** The day window: a button per day so far, and, on an earlier one, a line that says the game
 * hasn't moved. View only: nothing here acts on the game. */
export function DayWindowControl({
  days,
  through,
  today,
  onChange,
}: {
  days: DayInfo[];
  through: number;
  today: number;
  onChange: (day: number) => void;
}) {
  const lit = useLit();
  const weekday = days.find((d) => d.day === through)?.weekday;
  return (
    <section aria-label="Day window" className="day-window">
      <div className="days">
        {days.map((d) => (
          <button
            key={d.day}
            {...lit(`day:${d.day}`)}
            aria-pressed={d.day === through}
            onClick={() => onChange(d.day)}
          >
            Day {d.day}
          </button>
        ))}
      </div>
      {through !== today && (
        <p className="inline-row">
          Looking back at day {through}
          {weekday && `, ${capitalise(weekday)}`}. It's still day {today}.
          <button className="link" onClick={() => onChange(today)}>
            Back to today
          </button>
        </p>
      )}
    </section>
  );
}
