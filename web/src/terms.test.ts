import { describe, expect, it } from "vitest";
import type { TxnView } from "./api/generated/TxnView";
import { tableWords } from "./terms";

const txn = (over: Partial<TxnView>) =>
  ({ format: "cash", currency_paid: "GBP", currency_received: "GBP", ...over }) as TxnView;

describe("tableWords", () => {
  it("names only the words the table holds, and the reference every row has", () => {
    expect(tableWords([txn({})], "GBP")).toEqual(["Reference"]);
    expect(tableWords([txn({ format: "wire" }), txn({ format: "ach" })], "GBP")).toEqual([
      "ACH",
      "Wire",
      "Reference",
    ]);
  });

  it("explains FX when either side is foreign", () => {
    expect(tableWords([txn({ currency_received: "EUR" })], "GBP")).toEqual(["FX", "Reference"]);
    expect(tableWords([txn({ currency_paid: "EUR" })], "GBP")).toEqual(["FX", "Reference"]);
  });

  it("is empty for an empty table", () => {
    expect(tableWords([], "GBP")).toEqual([]);
  });
});
