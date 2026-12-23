import { describe, expect, it } from "vitest";
import { memoryStorage } from "../memoryStorage";
import { currentHint, dismiss, type HintId, type Moment } from "./hints";

const OPENING: Moment = { choice: null, dayEnded: false, alerted: true };

/** Browser storage with these hints already dismissed. */
function after(...hints: HintId[]) {
  const store = memoryStorage();
  hints.forEach((hint) => dismiss(store, hint));
  return store;
}

describe("currentHint", () => {
  it("explains the card first, then the alerts, then nothing", () => {
    expect(currentHint(after(), OPENING)).toBe("card");
    expect(currentHint(after("card"), OPENING)).toBe("alert");
    expect(currentHint(after("card", "alert"), OPENING)).toBeNull();
  });

  it("waits for an alert before explaining alerts", () => {
    expect(currentHint(after("card"), { ...OPENING, alerted: false })).toBeNull();
  });

  it("puts the choice just made ahead of everything else", () => {
    const closing: Moment = { choice: "close", dayEnded: true, alerted: true };
    expect(currentHint(after(), closing)).toBe("close");
    expect(currentHint(after("close"), closing)).toBe("cashout");
  });

  it("explains each kind of choice on its own", () => {
    expect(currentHint(after("close"), { ...OPENING, choice: "sar" })).toBe("sar");
    expect(currentHint(after("close", "sar"), { ...OPENING, choice: "edd" })).toBe("edd");
  });

  it("warns about the cash-out once a day has ended", () => {
    expect(currentHint(after(), { ...OPENING, dayEnded: true })).toBe("cashout");
  });
});
