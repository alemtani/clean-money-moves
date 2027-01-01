import type { DebriefView } from "../api/generated/DebriefView";
import { count } from "../format";
import { bracketName, bracketRange, closedLine } from "./score";

/** The score (PRD §3.6), which opens to its parts: the bracket the catch set, among every bracket
 * the case has, then the alerts closed, client by client. */
export function ScoreCard({ debrief }: { debrief: DebriefView }) {
  const { score, brackets } = debrief;
  return (
    <section aria-labelledby="score" className="score">
      <details>
        <summary>
          <h3 id="score">Your score: {score.total}</h3>
        </summary>
        <p>
          Bracket: <strong>{bracketName(score.bracket.bracket)}</strong> (
          {bracketRange(score.bracket)}). When, and on which report, you caught the launderer sets
          the bracket; the alerts you closed set the points within it.
        </p>
        <table aria-label="Brackets" className="brackets">
          <tbody>
            {brackets.map((row) => {
              const yours = row.floor === score.bracket.floor;
              return (
                <tr key={row.floor} className={yours ? "yours" : undefined}>
                  <th scope="row">{bracketName(row.bracket)}</th>
                  <td>{bracketRange(row)}</td>
                  <td>{yours ? "Yours" : ""}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
        <p>{closedLine(score)}</p>
        {score.clients.length > 0 && (
          <ul aria-label="Alerts closed by client" className="plain points">
            {score.clients.map((c) => (
              <li key={c.client}>
                <strong>{c.name}</strong>
                <span className="earned">{count(c.points, "alert")} closed</span>
              </li>
            ))}
          </ul>
        )}
      </details>
    </section>
  );
}
