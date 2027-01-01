import { expect, it } from "vitest";
import { staleNotice } from "./decisions";

it("names the button that wasn't applied", () => {
  const moved = "This game moved on in another tab.";
  expect(staleNotice({ type: "start_day" })).toBe(`${moved} Your "Start day" wasn't applied.`);
  expect(staleNotice({ type: "decide", client: "A", decision: "watch" })).toBe(
    `${moved} Your "Keep watching" wasn't applied.`,
  );
  expect(staleNotice({ type: "give_up" })).toBe(`${moved} Your "Give up" wasn't applied.`);
});
