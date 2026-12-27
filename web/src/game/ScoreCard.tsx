import type { DebriefView } from "../api/generated/DebriefView";
import type { GameView } from "../api/generated/GameView";
import type { Score } from "../api/generated/Score";
import { clientName } from "./clients";
import { bracketName, bracketRange, gradedScore, num, pointsRule, totalSum } from "./score";

/** The score (PRD §3.6), which opens to how the server worked it out: the bracket the catch set, among every
 * bracket the case has, then, once the reasons are graded, each client's points with the rule
 * that set them, and the total. */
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
        {score !== null && <Points view={view} score={score} debrief={debrief} />}
      </details>
      {score === null && (
        <p role="status" className="grading">
          {grading.status === "pending" ? (
            <>
              <span className="spinner" aria-hidden="true" /> Grading your reasons…
            </>
          ) : (
            "We couldn't work out your points yet. We'll keep trying: come back to this debrief later."
          )}
        </p>
      )}
    </section>
  );
}

function Points({ view, score, debrief }: { view: GameView; score: Score; debrief: DebriefView }) {
  return (
    <>
      <ul aria-label="Points by client" className="plain points">
        {score.clients.map((c) => (
          <li key={c.client}>
            <strong>{clientName(view, c.client)}</strong> · {num(c.points)}{" "}
            {c.points === 1 ? "point" : "points"}
            <br />
            <span className="rule">{pointsRule(c, score.decision_days)}</span>
          </li>
        ))}
      </ul>
      <p>
        Earned {num(score.earned)} of {num(score.max)}: {totalSum(score, debrief.bracket)}.
      </p>
    </>
  );
}
