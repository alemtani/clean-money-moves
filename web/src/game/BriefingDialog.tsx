import type { CaseHeader } from "../api/generated/CaseHeader";
import { Dialog, useOverlay } from "../overlay";

/** The case's story, over the game. `begun` is whether anything has been played. */
export function BriefingDialog({
  header,
  begun,
}: {
  header: CaseHeader;
  begun: boolean;
}) {
  const { overlay, close } = useOverlay();
  return (
    <Dialog open={overlay === "briefing"} label="Briefing" onClose={close}>
      <h1>{header.title}</h1>
      <p className="story">{header.briefing}</p>
      <button onClick={close}>{begun ? "Close" : "Start"}</button>
    </Dialog>
  );
}
