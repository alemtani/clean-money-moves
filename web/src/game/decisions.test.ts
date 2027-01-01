import { expect, it } from "vitest";
import { staleNotice } from "./decisions";

it("names what wasn't applied", () => {
  const moved = "This game moved on in another tab.";
  expect(staleNotice({ type: "end_day", started_at: 1, decisions: [], ended_at: 2 })).toBe(
    `${moved} What you decided here wasn't applied.`,
  );
  expect(staleNotice({ type: "give_up" })).toBe(`${moved} Giving up wasn't applied.`);
});
