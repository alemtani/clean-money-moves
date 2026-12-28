import { randomUUID } from "node:crypto";
import { test as base } from "@playwright/test";
import { signInAs } from "./accounts";

// The fixture is a ranked case, so each test plays it as its own signed-in player.

export { expect } from "@playwright/test";

export const test = base.extend<{ signedIn: void }>({
  signedIn: [
    async ({ context }, use) => {
      await signInAs(context, randomUUID());
      await use();
    },
    { auto: true },
  ],
});
