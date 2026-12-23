import type { CaseHeader } from "../api/generated/CaseHeader";
import { Dialog, useOverlay } from "../overlay";

/** The case's story, over the game. `startDay` is the day a game opens on, while nothing has been
 * played. */
export function BriefingDialog({
  header,
  startDay,
}: {
  header: CaseHeader;
  startDay: number | null;
}) {
  const { overlay, close } = useOverlay();
  return (
    <Dialog open={overlay === "briefing"} label="Briefing" onClose={close}>
      <h1>{header.title}</h1>
      <p className="story">{header.briefing}</p>
      <button onClick={close}>{startDay === null ? "Close" : `Start day ${startDay}`}</button>
    </Dialog>
  );
}
