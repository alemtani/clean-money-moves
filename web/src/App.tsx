import { Account, type AccountState, useAccount } from "./Account";
import { CaseList } from "./screens/CaseList";
import { DebriefScreen } from "./screens/DebriefScreen";
import { GameScreen } from "./screens/GameScreen";
import { Help } from "./screens/Help";
import { Dialog, OverlayProvider, useOverlay } from "./overlay";
import { useRoute } from "./route";
import { useSignIn } from "./useSignIn";

/** The app's name across the top of every screen, then the screen the route names, with help over
 * it when open. */
export function App() {
  const signIn = useSignIn();
  const account = useAccount(signIn.done);
  return (
    <OverlayProvider>
      <header className="app-bar">
        <span className="app-name">Clean Money Moves</span>
        {signIn.done && <Account account={account} />}
      </header>
      {signIn.done ? (
        <Screen notice={signIn.notice} account={account} />
      ) : (
        <main>
          <p role="status">Signing you in…</p>
        </main>
      )}
      <HelpDialog />
    </OverlayProvider>
  );
}

function HelpDialog() {
  const { overlay, close } = useOverlay();
  return (
    <Dialog open={overlay === "help"} label="Help" onClose={close}>
      <Help onClose={close} />
    </Dialog>
  );
}

/** `notice` is for the first screen: a sign-in that didn't work, say. */
function Screen({
  notice: firstNotice,
  account,
}: {
  notice: string | null;
  account: AccountState;
}) {
  const { route, notice, go } = useRoute(firstNotice);
  switch (route.screen) {
    case "cases":
      return <CaseList onOpen={go} notice={notice} account={account} />;
    case "game":
      return (
        <GameScreen key={route.gameId} gameId={route.gameId} client={route.client} onOpen={go} />
      );
    case "debrief":
      return <DebriefScreen key={route.gameId} gameId={route.gameId} onOpen={go} />;
  }
}
