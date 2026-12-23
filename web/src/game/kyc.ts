// The KYC card's lines, worded for display. The values all come from the client's view.
import type { ClientView } from "../api/generated/ClientView";
import type { Currency } from "../api/generated/Currency";
import { formatAmount, formatPayment } from "../format";

/** "Business · bakery · 1 account": kind, category if it has one, number of accounts. */
export function kycHeadline(client: ClientView): string {
  const kind = client.kind === "business" ? "Business" : "Individual";
  const n = client.accounts.length;
  const accounts = n === 1 ? "1 account" : `${n} accounts`;
  return [kind, client.category, accounts].filter((part) => part !== null).join(" · ");
}

/** The expected activity, a label and its values per line, amounts in the case's home currency. */
export function expectedLines(client: ClientView, home: Currency): [string, string[]][] {
  const e = client.expected;
  return [
    ["Money in a day", [formatAmount(e.daily_in, home)]],
    ["Money out a day", [formatAmount(e.daily_out, home)]],
    ["Usual payments", e.formats.map(formatPayment)],
    ["Usual counterparties", [e.counterparties]],
    ["Source of funds", [e.source_of_funds]],
  ];
}
