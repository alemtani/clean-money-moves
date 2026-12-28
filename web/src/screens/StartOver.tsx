import { useState } from "react";
import { errorMessage } from "./useLoaded";

/** Deletes the game, after a confirm, and starts the case again. `label` is the button's. */
export function StartOver({
  label = "Start over",
  onConfirm,
}: {
  label?: string;
  onConfirm: () => Promise<void>;
}) {
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function confirm() {
    setBusy(true);
    setError(null);
    try {
      await onConfirm();
    } catch (e) {
      setError(errorMessage(e));
      setBusy(false);
    }
  }

  if (!confirming)
    return (
      <button className="secondary" onClick={() => setConfirming(true)}>
        {label}
      </button>
    );
  return (
    <span className="inline-row">
      <span>Start over? This game will be deleted.</span>
      <button className="danger" onClick={confirm} disabled={busy}>
        Delete and start over
      </button>
      <button className="secondary" onClick={() => setConfirming(false)} disabled={busy}>
        Cancel
      </button>
      {error !== null && <span role="alert">Couldn't start over: {error}</span>}
    </span>
  );
}
