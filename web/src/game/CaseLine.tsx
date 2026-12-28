import type { CaseHeader } from "../api/generated/CaseHeader";
import { useAccountState } from "../Account";
import { useOverlay } from "../overlay";
import { BriefingDialog } from "./BriefingDialog";

/** The way back to the case list, which case this is, its briefing and help. Heads every game
 * screen. `startDay` is the day a game opens on, while nothing has been played. A guest has no list,
 * only practice, so there's a way back to it from any game but itself, or one that's over. */
export function CaseLine({
  header,
  startDay = null,
  backToPractice = false,
}: {
  header: CaseHeader;
  startDay?: number | null;
  backToPractice?: boolean;
}) {
  const { open } = useOverlay();
  const { loading, guest } = useAccountState();
  return (
    <>
      <p className="inline-row case-line">
        {guest
          ? backToPractice && <a href="#/">Guided practice</a>
          : !loading && <a href="#/">Your cases</a>}
        <span>
          {header.title} · {header.bank_name} · home currency {header.home_currency}
        </span>
        <button className="link" onClick={() => open("briefing")}>
          Briefing
        </button>
        <button className="link" onClick={() => open("help")}>
          Help
        </button>
      </p>
      <BriefingDialog header={header} startDay={startDay} />
    </>
  );
}
