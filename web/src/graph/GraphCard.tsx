import { useSyncExternalStore } from "react";

/** What the card under a graph says about the box or edge selected. */
export type Detail = { heading: string; title: string; lines: string[] };

/** Below this width a graph is drawn compact, without edge labels: the card carries them. */
export const PHONE = "(max-width: 640px)";

export function useMedia(query: string): boolean {
  return useSyncExternalStore(
    (changed) => {
      const list = window.matchMedia(query);
      list.addEventListener("change", changed);
      return () => list.removeEventListener("change", changed);
    },
    () => window.matchMedia(query).matches,
  );
}

/** The details of the selected box or edge, or a hint to tap one. */
export function GraphCard({ detail }: { detail: Detail | null | undefined }) {
  return (
    <section className={`graph-card${detail ? " selected" : ""}`} aria-label="Details">
      {detail ? (
        <>
          <h5>{detail.heading}</h5>
          <p>
            <strong>{detail.title}</strong>
          </p>
          {detail.lines.map((line, i) => (
            <p key={i}>{line}</p>
          ))}
        </>
      ) : (
        <p>Tap a box or a line for its details.</p>
      )}
    </section>
  );
}
