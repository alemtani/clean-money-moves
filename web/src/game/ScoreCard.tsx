import type { ClientPoints } from "../api/generated/ClientPoints";
import type { DebriefView } from "../api/generated/DebriefView";
import type { GameView } from "../api/generated/GameView";
import type { Score } from "../api/generated/Score";
import { clientName } from "./clients";
import { bracketName, bracketRange, gradedScore, num, pointsRule, reasonFor } from "./score";

/** The score (PRD §3.6), which opens to its parts: the bracket the catch set, among every bracket
 * the case has, then, once the reasons are graded, each reason beside the points its client
 * earned, and the points in all. */
export function ScoreCard({ view, debrief }: { view: GameView; debrief: DebriefView }) {
  const { bracket, brackets, grading } = debrief;
  const score = gradedScore(grading);
  return (
    <section aria-labelledby="score" className="score">
      <details>
        <summary>
          <h3 id="score">{score === null ? "Your score" : `Your score: ${score.total}`}</h3>
        </summary>
      <p>
        Bracket: <strong>{bracketName(bracket.bracket)}</strong> ({bracketRange(bracket)}). When,
        and on which attempt, you caught the launderer sets the bracket; your decisions on every
        client set the points within it.
      </p>
      <table aria-label="Brackets" className="brackets">
        <tbody>
          {brackets.map((row) => {
            const yours = row.floor === bracket.floor;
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
        {score !== null && <Points view={view} score={score} />}
      </details>
      {score === null && (
        <p role="status" className="grading">
          {grading.status === "pending" ? (
            <>
              <span className="spinner" aria-hidden="true" /> Grading your reasons…
            </>
          ) : (
            "We couldn't work out your points yet. We'll keep trying, and they'll show up here."
          )}
        </p>
      )}
    </section>
  );
}

function Points({ view, score }: { view: GameView; score: Score }) {
  return (
    <>
      <ul aria-label="Points by client" className="plain points">
        {score.clients.map((c) => (
          <PointsRow key={c.client} view={view} points={c} />
        ))}
      </ul>
      <p>
        You earned {num(score.earned)} of {num(score.max)} points.
      </p>
    </>
  );
}

function PointsRow({ view, points }: { view: GameView; points: ClientPoints }) {
  const reason = reasonFor(view, points.client);
  return (
    <li>
      <div>
        <strong>{clientName(view, points.client)}</strong>
        <p className="rule">{pointsRule(points)}</p>
        {reason !== null && <p className="reason">“{reason}”</p>}
      </div>
      <strong className="earned">
        {num(points.points)} {points.points === 1 ? "point" : "points"}
      </strong>
    </li>
  );
}
