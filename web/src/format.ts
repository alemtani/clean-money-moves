// Display formatting. Nothing here decides anything: the values all come from the view.
import type { AccountId } from "./api/generated/AccountId";
import type { Currency } from "./api/generated/Currency";
import type { GameView } from "./api/generated/GameView";
import type { PaymentFormat } from "./api/generated/PaymentFormat";
import type { TxnView } from "./api/generated/TxnView";

/** A minute of the day (0–1439) as `HH:MM`. */
export function formatTime(minute: number): string {
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${pad(Math.floor(minute / 60))}:${pad(minute % 60)}`;
}

/** An amount in its own currency, in British style to match the fixture's UK bank. */
export function formatAmount(amount: number, currency: Currency): string {
  return new Intl.NumberFormat("en-GB", { style: "currency", currency }).format(amount);
}

/** An amount to read at a glance: "£607", "£2.8k", "£2.28m". Its exact figure is a tap away. */
export function formatShort(amount: number, currency: Currency): string {
  return new Intl.NumberFormat("en-GB", {
    style: "currency",
    currency,
    notation: "compact",
    ...(amount < 1000 ? { maximumFractionDigits: 0 } : { maximumSignificantDigits: 3 }),
  }).format(amount);
}

const PAYMENT: Record<PaymentFormat, string> = {
  ach: "ACH",
  bitcoin: "Bitcoin",
  cash: "Cash",
  cheque: "Cheque",
  credit_card: "Credit card",
  reinvestment: "Reinvestment",
  wire: "Wire",
};

export function formatPayment(format: PaymentFormat): string {
  return PAYMENT[format];
}

/** "1 report", "3 reports". */
export function count(n: number, noun: string): string {
  return `${n} ${noun}${n === 1 ? "" : "s"}`;
}

/** Whether the account is one of the client's in the view. */
function isOwn(view: GameView, account: AccountId): boolean {
  return view.client?.accounts.some((a) => a.id === account) ?? false;
}

/** The client's name for an account of theirs, else the counterparty's name, else the bare ID. */
export function accountName(view: GameView, account: AccountId): string {
  if (view.client !== null && isOwn(view, account)) return view.client.name;
  return view.counterparties.find((c) => c.account === account)?.name ?? account;
}

/** The server's home-currency equivalent of a foreign amount; nothing for one already in it. */
export function homeEquivalent(
  equivalent: number,
  currency: Currency,
  home: Currency,
): string | null {
  return currency === home ? null : `≈ ${formatAmount(equivalent, home)}`;
}

/** "FX" for a figure in foreign currency: any amount behind it in a currency other than the
 * bank's home one (US dollars included). Nothing for the home currency. */
export function fxTag(home: Currency, currencies: readonly Currency[]): "FX" | null {
  return currencies.some((c) => c !== home) ? "FX" : null;
}

/** An amount as a graph label writes it: the amount, then its FX tag if it has one. */
export function withTag(amount: string, tag: string | null): string {
  return tag === null ? amount : `${amount} ${tag}`;
}

/** A note for a transaction that never leaves the client: the same account, or another of its
 * own. Nothing for any other transaction. Currencies on the row show a conversion. */
export function ownAccountNote(view: GameView, txn: TxnView): string | null {
  if (!isOwn(view, txn.from) || !isOwn(view, txn.to)) return null;
  return txn.from === txn.to ? "(same account)" : "(their other account)";
}

/** A word with its first letter in capitals, as a weekday is shown. */
export function capitalise(word: string): string {
  return word.charAt(0).toUpperCase() + word.slice(1);
}
