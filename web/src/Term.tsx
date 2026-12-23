import { useEffect, useId, useRef, useState } from "react";
import { isWord, meaning, type Word } from "./terms";

/** The bubble's width in app.css, and the gap it keeps from the word and the screen's edge. */
const WIDTH = 280;
const GAP = 8;

/** An underlined word, or `text` standing for it, that says what it means in a small bubble when clicked, tapped or pressed.
 * The bubble is a native popover, so Escape, a click elsewhere or a second click closes it; a
 * scroll closes it too, since it doesn't move with its word. */
export function Term({ word, text = word }: { word: Word; text?: string }) {
  const id = useId();
  const button = useRef<HTMLButtonElement>(null);
  const bubble = useRef<HTMLSpanElement>(null);
  const [open, setOpen] = useState(false);
  useEffect(() => {
    if (!open) return;
    const hide = () => bubble.current?.hidePopover();
    addEventListener("scroll", hide, { capture: true, passive: true });
    return () => removeEventListener("scroll", hide, { capture: true });
  }, [open]);
  /** Under the word, or over it in the lower half of the screen; never past the right edge. */
  const place = () => {
    const at = button.current!.getBoundingClientRect();
    const { style } = bubble.current!;
    const below = at.bottom < innerHeight / 2;
    style.left = `${Math.max(GAP, Math.min(at.left, innerWidth - WIDTH - GAP))}px`;
    style.top = below ? `${at.bottom + GAP}px` : "auto";
    style.bottom = below ? "auto" : `${innerHeight - at.top + GAP}px`;
  };
  return (
    <>
      <button ref={button} type="button" className="term" popoverTarget={id} aria-describedby={id}>
        {text}
      </button>
      <span
        ref={bubble}
        id={id}
        role="tooltip"
        popover="auto"
        className="bubble"
        onBeforeToggle={(e) => e.newState === "open" && place()}
        onToggle={(e) => setOpen(e.newState === "open")}
      >
        {meaning(word)}
      </span>
    </>
  );
}

/** `text`, underlined if it's a word with a bubble. */
export function MaybeTerm({ text }: { text: string }) {
  return isWord(text) ? <Term word={text} /> : text;
}
