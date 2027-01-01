import { staleNotice } from "./decisions";
import type { useAction } from "./useAction";

/** Why the last action didn't count, if it didn't. */
export function Problems({ action }: { action: ReturnType<typeof useAction> }) {
  const { problem } = action;
  switch (problem?.kind) {
    case undefined:
      return null;
    // The view is already the other tab's.
    case "stale":
      return (
        <p role="alert" className="banner warning">
          {staleNotice(problem.action)}
        </p>
      );
    case "refused":
      return <p role="alert">{problem.reason}</p>;
    case "failed":
      return <p role="alert">Something went wrong: {problem.message}</p>;
    case "network":
      return (
        <p role="alert">
          No connection.{" "}
          <button onClick={action.retry} disabled={action.pending}>
            Try again
          </button>
        </p>
      );
  }
}
