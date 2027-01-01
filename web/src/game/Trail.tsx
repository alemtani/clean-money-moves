import type { OtherClient } from "../api/generated/OtherClient";
import type { Trail as TrailView } from "../api/generated/Trail";
import type { TrailDay } from "../api/generated/TrailDay";

/** The launderer's days with the player's own moves on them, ending on what the money was for. The
 * server words all of it. */
export function Trail({ trail }: { trail: TrailView }) {
  return (
    <section aria-labelledby="trail" className="trail">
      <h3 id="trail">The trail</h3>
      {trail.sections.map((section) => (
        <div key={section.days[0]?.day}>
          {section.heading !== null && <h4 className="after">{section.heading}</h4>}
          <ol className="plain" aria-label={section.heading ?? "The trail"}>
            {section.days.map((day) => (
              <Day key={day.day} day={day} />
            ))}
          </ol>
        </div>
      ))}
      <div className="ending">
        <h4>Where the money was going</h4>
        <p>{trail.ending}</p>
      </div>
    </section>
  );
}

function Day({ day }: { day: TrailDay }) {
  return (
    <li className={day.report_here === null ? undefined : "report-day"}>
      <h4>
        Day {day.day}
        {day.new_alerts.length > 0 && (
          <span className="new-alerts">
            . New {day.new_alerts.length === 1 ? "alert" : "alerts"}: {day.new_alerts.join(", ")}
          </span>
        )}
      </h4>
      <p>{day.text}</p>
      {day.report_here !== null && (
        <>
          <p className="report-here">{day.report_here.line}</p>
          <p className="reason">A strong reason: {day.report_here.strong_reason}</p>
        </>
      )}
      {day.you !== null && <p className="you">{day.you}</p>}
    </li>
  );
}

/** The innocent clients the player decided on: what they did about each, then the right reason. */
export function OtherClients({ clients }: { clients: OtherClient[] }) {
  if (clients.length === 0) return null;
  return (
    <section aria-labelledby="others" className="others">
      <h3 id="others">The other clients</h3>
      <ul className="plain" aria-labelledby="others">
        {clients.map((c) => (
          <li key={c.client}>
            <h4>{c.name}</h4>
            {c.you.map((line) => (
              <p key={line} className="you">
                {line}
              </p>
            ))}
            <p>
              <strong>The right reason:</strong> {c.right_reason}
            </p>
          </li>
        ))}
      </ul>
    </section>
  );
}
