// The day window: a view-only look at the game through an earlier day (DESIGN.md §2, step 4).
// It's view state, so it lives in the app, and it cuts only what the server already sent.
import type { GameView } from "../api/generated/GameView";

/** The day the window shows through, and the day it was set on. */
export type DayWindow = { through: number; setOn: number };

/** The day the window shows through. One set on an earlier day is spent: the next day opens on
 * today, so End day never leaves its new transactions out of sight. */
export function through(window: DayWindow | null, today: number): number {
  return window !== null && window.setOn === today ? window.through : today;
}

/** The view cut to days 1..n: its transactions, days, daily totals, first appearances, the
 * counterparties in those transactions, and each alert as it stood on day n, with the alerts
 * on each transaction to match. The game's status is left alone. Through the view's last day
 * or later, the view itself. */
export function windowView(view: GameView, n: number): GameView {
  const lastDay = view.facts.days.at(-1)?.day ?? 0;
  if (n >= lastDay) return view;
  const alerts = view.alerts
    .map((a) => ({ ...a, updates: a.updates.filter((u) => u.day <= n) }))
    .filter((a) => a.updates.length > 0);
  const holding = new Map<string, string[]>();
  for (const a of alerts) {
    for (const id of a.updates.flatMap((u) => u.txns)) {
      holding.set(id, [...(holding.get(id) ?? []), a.id]);
    }
  }
  const transactions = view.transactions
    .filter((t) => t.day <= n)
    .map((t) => ({ ...t, alerts: holding.get(t.id) ?? [] }));
  const seen = new Set(transactions.flatMap((t) => [t.from, t.to]));
  return {
    ...view,
    alerts,
    transactions,
    counterparties: view.counterparties.filter((c) => seen.has(c.account)),
    facts: {
      days: view.facts.days.filter((d) => d.day <= n),
      daily: view.facts.daily.map((c) => ({ ...c, days: c.days.filter((d) => d.day <= n) })),
      first_seen: view.facts.first_seen.filter((f) => f.day <= n),
    },
  };
}
