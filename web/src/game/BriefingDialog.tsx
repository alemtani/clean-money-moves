import type { CaseHeader } from "../api/generated/CaseHeader";
import { Dialog, useOverlay } from "../overlay";
import { Fold, HOW_TO_PLAY, Points } from "../screens/Help";

const PRIMER_SEEN_KEY = "ftml.primerSeen";

/** The case's story and your bank, over the game. How to play is open until the first briefing is
 * closed, and folded after. `startDay` is the day a game opens on, while nothing has been played. */
export function BriefingDialog({
  header,
  startDay,
}: {
  header: CaseHeader;
  startDay: number | null;
}) {
  const { overlay, close } = useOverlay();
  const onClose = () => {
    localStorage.setItem(PRIMER_SEEN_KEY, "1");
    close();
  };
  return (
    <Dialog open={overlay === "briefing"} label="Briefing" onClose={onClose}>
      <h1>{header.title}</h1>
      <p>
        Your bank: {header.bank_name} ({header.country}). Its home currency is{" "}
        {header.home_currency}: an amount in any other is tagged FX.
      </p>
      <p>{header.briefing}</p>
      <Fold title="How to play" open={localStorage.getItem(PRIMER_SEEN_KEY) === null}>
        <Points points={HOW_TO_PLAY} />
      </Fold>
      <button onClick={onClose}>{startDay === null ? "Close" : `Start day ${startDay}`}</button>
    </Dialog>
  );
}
