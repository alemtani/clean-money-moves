import { describe, expect, it } from "vitest";
import type { ClientView } from "../api/generated/ClientView";
import { expectedLines, kycHeadline } from "./kyc";

const account = (id: string) => ({ id, number: id, bank_name: "Fixture Bank" });

// The fixture's clients B and C (v1.json; EXPECTED.md "Client cards").
const robin: ClientView = {
  id: "B",
  name: "Robin Testwell",
  kind: "individual",
  category: null,
  description: "",
  expected: {
    daily_in: 70,
    daily_out: 50,
    formats: ["ach", "credit_card"],
    counterparties: "An employer, a landlord and local shops.",
    source_of_funds: "A monthly salary.",
  },
  accounts: [account("acc_b1")],
};
const club: ClientView = {
  ...robin,
  id: "C",
  kind: "business",
  category: "football club",
  expected: {
    daily_in: 300,
    daily_out: 150,
    formats: ["ach"],
    counterparties: "Local businesses that sponsor the club or rent its boxes.",
    source_of_funds: "Sponsorship, box renewals and gate money.",
  },
  accounts: [account("acc_c1"), account("acc_c2")],
};

describe("kycHeadline", () => {
  it("names the kind, the category when there is one, and the number of accounts", () => {
    expect(kycHeadline(robin)).toBe("Individual · 1 account");
    expect(kycHeadline(club)).toBe("Business · football club · 2 accounts");
  });
});

describe("expectedLines", () => {
  it("shows the day's money in the case's home currency and who the client deals with", () => {
    expect(expectedLines(club, "GBP")).toEqual([
      ["Expected a day", "£300 in, £150 out"],
      ["Deals with", "Local businesses that sponsor the club or rent its boxes."],
    ]);
  });

  it("shortens large amounts to read at a glance", () => {
    const busy = { ...club, expected: { ...club.expected, daily_in: 2_380_000, daily_out: 1_200 } };
    expect(expectedLines(busy, "GBP")[0]).toEqual(["Expected a day", "£2.38m in, £1.2k out"]);
  });
});
