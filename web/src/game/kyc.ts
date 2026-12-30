// The KYC card's lines, worded for display. The values all come from the client's view.
import type { ClientView } from "../api/generated/ClientView";
import type { Currency } from "../api/generated/Currency";
import { formatShort } from "../format";

/** "Business · bakery · 1 account": kind, category if it has one, number of accounts. */
export function kycHeadline(client: ClientView): string {
  const kind = client.kind === "business" ? "Business" : "Individual";
  const n = client.accounts.length;
  const accounts = n === 1 ? "1 account" : `${n} accounts`;
  return [kind, client.category, accounts].filter((part) => part !== null).join(" · ");
}

/** The expected activity, a label and its text per line: the day's money, in the case's home
 * currency, and who the client deals with. */
export function expectedLines(client: ClientView, home: Currency): [string, string][] {
  const { daily_in, daily_out, counterparties } = client.expected;
  return [
    ["Expected a day", `${formatShort(daily_in, home)} in, ${formatShort(daily_out, home)} out`],
    ["Deals with", counterparties],
  ];
}
