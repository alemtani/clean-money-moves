// Who's playing, at the right of the app bar: a guest can sign in, and a signed-in player opens
// their account to change their alias or sign out.
import { type FormEvent, useEffect, useState } from "react";
import { api } from "./api";
import { Dialog, useOverlay } from "./overlay";
import { errorMessage } from "./screens/useLoaded";
import { begin, googleApp } from "./signIn";

const google = googleApp(import.meta.env);

/** Where Google sends the player back to: the app's own address, without a query or hash. */
export const homeUrl = () => `${location.origin}${location.pathname}`;

export function Account() {
  const [alias, setAlias] = useState<string | null>(null);
  const [loaded, setLoaded] = useState(false);
  const { overlay, open, close } = useOverlay();
  useEffect(() => {
    // Who's signed in is a label: if it can't be read, the app works without it.
    api
      .getAccount()
      .then((account) => {
        setAlias(account?.alias ?? null);
        setLoaded(true);
      })
      .catch(() => {});
  }, []);
  if (!loaded) return null;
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

function SignIn({ app }: { app: NonNullable<typeof google> }) {
  const go = async () => location.assign(await begin(app, homeUrl(), sessionStorage));
  return (
    <span className="who">
      <button className="link" onClick={go}>
        Sign in with Google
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
