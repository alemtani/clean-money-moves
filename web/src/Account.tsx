// Who's playing, at the right of the app bar: a guest can sign in, and a signed-in player opens
// their account to change their alias or sign out.
import { createContext, type FormEvent, useContext, useEffect, useState } from "react";
import { api } from "./api";
import { Dialog, useOverlay } from "./overlay";
import { errorMessage } from "./screens/useLoaded";
import { begin, type GoogleApp, googleApp } from "./signIn";

/** The Google app this build signs in with, if any. */
export const google = googleApp(import.meta.env);

/** Sends the player to Google. */
export const signIn = async (app: GoogleApp) =>
  location.assign(await begin(app, homeUrl(), sessionStorage));

/** Who's playing. */
export interface AccountState {
  loading: boolean;
  /** Whether it could be read. If not, the app works as if signed in, without the label. */
  known: boolean;
  /** None for a guest. */
  alias: string | null;
  /** Known to be a guest. */
  guest: boolean;
  setAlias: (alias: string) => void;
  /** Reads it again, for when the session may have ended. */
  reload: () => void;
}

/** Reads the account once `ready`: after a sign-in has finished. */
export function useAccount(ready: boolean): AccountState {
  const [state, setState] = useState({ loading: true, known: false, alias: null as string | null });
  const reload = () => {
    setState((s) => ({ ...s, loading: true }));
    api
      .getAccount()
      .then((account) => setState({ loading: false, known: true, alias: account?.alias ?? null }))
      .catch(() => setState({ loading: false, known: false, alias: null }));
  };
  useEffect(() => {
    if (ready) reload();
  }, [ready]);
  return {
    ...state,
    guest: state.known && state.alias === null,
    setAlias: (alias) => setState((s) => ({ ...s, alias })),
    reload,
  };
}

/** Who's playing, for the screens. */
export const AccountContext = createContext<AccountState>({
  loading: true,
  known: false,
  alias: null,
  guest: false,
  setAlias: () => {},
  reload: () => {},
});
export const useAccountState = () => useContext(AccountContext);

/** Where Google sends the player back to: the app's own address, without a query or hash. */
export const homeUrl = () => `${location.origin}${location.pathname}`;

export function Account({ account }: { account: AccountState }) {
  const { known, alias, setAlias } = account;
  const { overlay, open, close } = useOverlay();
  if (!known) return null;
  if (alias === null) return google === null ? null : <SignIn app={google} />;
  return (
    <>
      <span className="who">
        Signed in as{" "}
        <button className="link" onClick={() => open("account")}>
          {alias}
        </button>
      </span>
      <Dialog open={overlay === "account"} label="Your account" onClose={close}>
        <AccountWindow alias={alias} onChanged={setAlias} onClose={close} />
      </Dialog>
    </>
  );
}

function SignIn({ app }: { app: GoogleApp }) {
  return (
    <span className="who">
      <button className="link" onClick={() => signIn(app)}>
        Sign in to play
      </button>
    </span>
  );
}

function AccountWindow({
  alias,
  onChanged,
  onClose,
}: {
  alias: string;
  onChanged: (alias: string) => void;
  onClose: () => void;
}) {
  const [draft, setDraft] = useState(alias);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<{ text: string; bad: boolean } | null>(null);

  async function save(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    try {
      const result = await api.changeAlias(draft);
      if (result.kind === "changed") {
        onChanged(result.alias);
        setMessage({ text: "Saved.", bad: false });
      } else {
        setMessage({ text: result.reason, bad: true });
      }
    } catch (e) {
      setMessage({ text: errorMessage(e), bad: true });
    }
    setBusy(false);
  }

  async function signOut() {
    setBusy(true);
    try {
      await api.signOut();
      // Every screen holds the old player's games, so the app starts again as a guest.
      location.replace(`${homeUrl()}#/`);
      location.reload();
    } catch (e) {
      setMessage({ text: errorMessage(e), bad: true });
      setBusy(false);
    }
  }

  return (
    <div className="account">
      <h1>Your account</h1>
      <form onSubmit={save}>
        <label htmlFor="alias">Alias</label>
        <p className="muted">The name other players may see. Your email is never shown.</p>
        <div className="inline-row">
          <input
            id="alias"
            value={draft}
            maxLength={20}
            autoComplete="off"
            spellCheck={false}
            onChange={(e) => setDraft(e.target.value)}
          />
          <button disabled={busy || draft === alias}>Save</button>
        </div>
        {message !== null && <p role={message.bad ? "alert" : "status"}>{message.text}</p>}
      </form>
      <div className="inline-row">
        <button onClick={onClose}>Close</button>
        <button className="secondary" onClick={signOut} disabled={busy}>
          Sign out
        </button>
        <a href="/privacy.html">Privacy</a>
      </div>
    </div>
  );
}
