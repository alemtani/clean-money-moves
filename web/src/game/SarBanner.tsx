import type { GameView } from "../api/generated/GameView";

/** The result of last night's SAR, in the server's words: the morning banner, or the verdict
 * screen's when the game ended that night. */
export function SarBanner({ view: { banner } }: { view: GameView }) {
  if (banner === null) return null;
  return (
    <p role="status" className={banner.result === "innocent" ? "banner" : "banner right"}>
      {banner.text}
    </p>
  );
}
