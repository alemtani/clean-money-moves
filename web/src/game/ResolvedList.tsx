import type { GameView } from "../api/generated/GameView";

/** The resolved clients, closed or cleared, in the order they were decided: each one's name, how,
 * the day and the reason given. They have no tab. */
export function ResolvedList({ view }: { view: GameView }) {
  if (view.resolved.length === 0) return null;
  return (
    <section aria-labelledby="resolved" className="resolved">
      <h3 id="resolved">Resolved</h3>
      <ol aria-labelledby="resolved">
        {view.resolved.map((r) => (
          <li key={r.client}>
            <p>
              Day {r.day} · {r.name} ·{" "}
              <span className={r.resolution === "cleared" ? "cleared-mark" : "closed-mark"}>
                {r.resolution === "cleared" ? "Cleared" : "Closed"}
              </span>
            </p>
            <p>“{r.reason}”</p>
          </li>
        ))}
      </ol>
    </section>
  );
}
