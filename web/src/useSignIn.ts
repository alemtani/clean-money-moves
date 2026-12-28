import { useEffect, useState } from "react";
import { homeUrl } from "./Account";
import { api } from "./api";
import { errorMessage } from "./screens/useLoaded";
import { finish } from "./signIn";

/** The page's query is read once, when the app loads, and taken off the address, so a refresh
 * doesn't try a used code. A finished sign-in lands on the case list. */
const returned = finish(location.search, homeUrl(), sessionStorage);
if (location.search !== "") history.replaceState(null, "", `${location.pathname}#/`);
const finishing =
  returned.kind === "code"
    ? api.signIn(returned.request).then(
        () => null,
        (e: unknown) => errorMessage(e),
      )
    : Promise.resolve(returned.kind === "failed" ? returned.notice : null);

/** Whether a sign-in is still being finished, and what to say if it didn't work. */
export function useSignIn(): { done: boolean; notice: string | null } {
  const [state, setState] = useState({
    done: returned.kind === "nothing",
    notice: null as string | null,
  });
  useEffect(() => {
    if (!state.done) finishing.then((notice) => setState({ done: true, notice }));
  }, []);
  return state;
}
