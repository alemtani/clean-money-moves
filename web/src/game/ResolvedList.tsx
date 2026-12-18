import type { GameView } from "../api/generated/GameView";

/** The resolved clients in the order they were decided: each one's name, the day and the reason
 * given. They have no tab. */
export function ResolvedList({ view }: { view: GameView }) {
  if (view.resolved.length === 0) return null;
  return (
    <section aria-labelledby="resolved" className="resolved">
      <h3 id="resolved">Resolved</h3>
      <ol aria-labelledby="resolved">
        {view.resolved.map((r) => (
          <li key={r.client}>
            <p>
              Day {r.day} · {r.name}
            </p>
            <p>“{r.reason}”</p>
          </li>
        ))}
      </ol>
    </section>
  );
}
