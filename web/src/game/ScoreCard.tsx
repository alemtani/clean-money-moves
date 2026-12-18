import type { DebriefView } from "../api/generated/DebriefView";
import type { GameView } from "../api/generated/GameView";
import { clientName } from "./clients";
import { bracketName, bracketRange, num, pointsRule, totalSum } from "./score";

/** The score (PRD §3.6), as the server worked it out: the bracket the catch set, among every
 * bracket the case has, then each client's points with the rule that set them, and the total. */
export function ScoreCard({ view, debrief }: { view: GameView; debrief: DebriefView }) {
  const { bracket, brackets, score } = debrief;
  return (
    <section aria-labelledby="score" className="score">
      <h3 id="score">Your score: {score.total}</h3>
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
        Earned {num(score.earned)} of {num(score.max)}: {totalSum(score, bracket)}.
      </p>
      <p className="note">Reasons aren't graded yet: each one counts as sure, p = 1.</p>
    </section>
  );
}
