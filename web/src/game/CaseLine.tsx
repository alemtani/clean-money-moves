import type { CaseHeader } from "../api/generated/CaseHeader";
import { useOverlay } from "../overlay";
import { BriefingDialog } from "./BriefingDialog";

/** The way back to the case list, which case this is, its briefing and help. Heads every game
 * screen. `day` is the day being played, if any. */
export function CaseLine({ header, day = null }: { header: CaseHeader; day?: number | null }) {
  const { open } = useOverlay();
  return (
    <>
      <p className="inline-row">
        <a href="#/">Your cases</a>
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
      <BriefingDialog header={header} day={day} />
    </>
  );
}
