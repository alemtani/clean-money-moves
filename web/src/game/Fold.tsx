import { type ReactNode, useState } from "react";

/** A section folded until asked for. Its content is drawn only while open. */
export function Fold({ title, children }: { title: string; children: () => ReactNode }) {
  const [open, setOpen] = useState(false);
  return (
    <div className="fold">
      <button className="unfold" aria-expanded={open} onClick={() => setOpen(!open)}>
        {title}
      </button>
      {open && children()}
    </div>
  );
}
