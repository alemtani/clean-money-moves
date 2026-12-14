import type { DayInfo } from "../api/generated/DayInfo";
import { capitalise } from "../format";

/** The day window: "Through day N", a slider from day 1 to today, and the way back to today.
 * View only: nothing here acts on the game. */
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
  const weekday = days.find((d) => d.day === through)?.weekday;
  return (
    <section aria-label="Day window" className="day-window">
      <div className="inline-row">
        <span className="label">Day window</span>
        <strong>
          Through day {through}
          {weekday && ` · ${capitalise(weekday)}`}
        </strong>
        {through === today ? (
          <span className="today">Today</span>
        ) : (
          <button className="secondary" onClick={() => onChange(today)}>
            Back to today
          </button>
        )}
      </div>
      <input
        type="range"
        aria-label="Through day"
        min={1}
        max={today}
        value={through}
        onChange={(e) => onChange(Number(e.target.value))}
      />
      <div className="ticks" aria-hidden="true">
        {days.map((d) => (
          <span key={d.day} className={d.day === through ? "selected" : undefined}>
            d{d.day}
          </span>
        ))}
      </div>
      <p className="note">
        View only: what is below stops at day {through}. The game stays on today.
      </p>
    </section>
  );
}
