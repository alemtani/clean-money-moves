import { Account, AccountContext, useAccount } from "./Account";
import { DebriefScreen } from "./screens/DebriefScreen";
import { GameScreen } from "./screens/GameScreen";
import { Help } from "./screens/Help";
import { Home } from "./screens/Home";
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
        <AccountContext.Provider value={account}>
          <Screen notice={signIn.notice} />
        </AccountContext.Provider>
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

/** `notice` is for the first screen: a sign-in that didn't work, say. Home shows its own, or passes
 * it on to the game it opens. */
function Screen({ notice: firstNotice }: { notice: string | null }) {
  const { route, notice, go } = useRoute(firstNotice);
  if (route.screen === "cases") return <Home onOpen={go} notice={notice} />;
  const { gameId } = route;
  return (
    <>
      {notice !== null && (
        <p role="alert" className="banner warning notice">
          {notice}
        </p>
      )}
      {route.screen === "game" ? (
        <GameScreen key={gameId} gameId={gameId} client={route.client} onOpen={go} />
      ) : (
        <DebriefScreen key={gameId} gameId={gameId} onOpen={go} />
      )}
    </>
  );
}
