/** Asks again `ms` after each answer, or each failed call, and shows the answers. Returns how to
 * stop, after which an answer still on its way isn't shown. */
export function checkAgain<T>(
  ms: number,
  ask: () => Promise<T>,
  show: (value: T) => void,
): () => void {
  let live = true;
  let timer: ReturnType<typeof setTimeout>;
  const wait = () => {
    timer = setTimeout(() => {
      ask()
        .then(
          (value) => {
            if (live) show(value);
          },
          // A failed call leaves the page as it is; the next one may work.
          () => undefined,
        )
        .then(() => {
          if (live) wait();
        });
    }, ms);
  };
  wait();
  return () => {
    live = false;
    clearTimeout(timer);
  };
}

/** The soonest of the waits the server gave, or `null` if there's nothing to wait for. */
export function soonest(waits: (number | null)[]): number | null {
  const given = waits.filter((ms) => ms !== null);
  return given.length === 0 ? null : Math.min(...given);
}
