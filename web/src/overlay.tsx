// A pop-up over the current screen: the case's briefing, help, or the player's account. Which one is open is view state,
// kept in the history entry rather than the hash: Back closes it, a refresh keeps it open, and the
// screen under it keeps its own route.
import { createContext, type ReactNode, useContext, useEffect, useRef, useState } from "react";

const OVERLAYS = ["briefing", "help", "account"] as const;
export type Overlay = (typeof OVERLAYS)[number];

/** The overlay a history entry's state names, if any. */
export function overlayOf(state: unknown): Overlay | null {
  const overlay = (state as { overlay?: unknown } | null)?.overlay;
  return OVERLAYS.find((known) => known === overlay) ?? null;
}

interface Overlays {
  overlay: Overlay | null;
  /** Opens one in a new history entry on the same route, so Back closes it. */
  open: (overlay: Overlay) => void;
  close: () => void;
}

const OverlayContext = createContext<Overlays>({ overlay: null, open: () => {}, close: () => {} });

export function OverlayProvider({ children }: { children: ReactNode }) {
  const [overlay, setOverlay] = useState(() => overlayOf(history.state));
  useEffect(() => {
    const onPop = () => setOverlay(overlayOf(history.state));
    addEventListener("popstate", onPop);
    return () => removeEventListener("popstate", onPop);
  }, []);
  const open = (next: Overlay) => {
    history.pushState({ overlay: next }, "", location.hash);
    setOverlay(next);
  };
  // Back to the entry it was opened from; `popstate` clears it.
  const close = () => history.back();
  return (
    <OverlayContext.Provider value={{ overlay, open, close }}>{children}</OverlayContext.Provider>
  );
}

export const useOverlay = () => useContext(OverlayContext);

/** A modal dialog, shown while `open`. Escape calls `onClose`. Its content is rebuilt on each
 * opening, so it starts afresh. */
export function Dialog({
  open,
  label,
  onClose,
  children,
}: {
  open: boolean;
  label: string;
  onClose: () => void;
  children: ReactNode;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const dialog = ref.current!;
    if (open && !dialog.open) dialog.showModal();
    if (!open && dialog.open) dialog.close();
  }, [open]);
  return (
    <dialog
      ref={ref}
      aria-label={label}
      onCancel={(e) => {
        e.preventDefault();
        onClose();
      }}
    >
      {open && children}
    </dialog>
  );
}
