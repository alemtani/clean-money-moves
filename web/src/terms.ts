// The words a new player may not know, each with the one sentence its bubble says. General
// meanings only, never anything about a case.
import type { TxnView } from "./api/generated/TxnView";

const MEANING = {
  "laundering money":
    "Passing dirty money through ordinary-looking accounts until nobody can tell where it came from.",
  SAR: "Each one files a suspicious activity report (SAR).",
  "Expected a day": "What the client said to expect. Real banks set this by the month.",
  ACH: "An everyday electronic transfer, for wages, bills and suppliers.",
  Wire: "A single bank-to-bank transfer, often large, urgent or abroad.",
  Reinvestment: "Money moved within the client's own account, such as into savings.",
  FX: "A payment that isn't in your bank's home currency.",
  Reference: "What the payer typed, which nobody has checked.",
} as const;

export type Word = keyof typeof MEANING;

export function meaning(word: Word): string {
  return MEANING[word];
}

/** Whether `text` is a word with a bubble. */
export function isWord(text: string): text is Word {
  return Object.hasOwn(MEANING, text);
}

/** The words worth explaining above a table of these transactions: the formats that need it and
 * FX, where they appear, then the reference every row has. */
export function tableWords(transactions: TxnView[], home: string): Word[] {
  const has = (format: TxnView["format"]) => transactions.some((t) => t.format === format);
  const fx = transactions.some((t) => t.currency_paid !== home || t.currency_received !== home);
  return [
    ...(has("ach") ? (["ACH"] as const) : []),
    ...(has("wire") ? (["Wire"] as const) : []),
    ...(has("reinvestment") ? (["Reinvestment"] as const) : []),
    ...(fx ? (["FX"] as const) : []),
    ...(transactions.length > 0 ? (["Reference"] as const) : []),
  ];
}
