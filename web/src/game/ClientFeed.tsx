import { useState } from "react";
import type { ClientView } from "../api/generated/ClientView";
import type { GameView } from "../api/generated/GameView";
import { formatPayment } from "../format";
import { singledOut } from "./alerts";
import { clientTransactions } from "./clients";
import { type FeedFilter, filterFeed, filterOptions, NO_FILTER } from "./feed";
import { TxnTable } from "./TxnTable";

/** Every payment of the client in the view, with every column, filtered. The ones `day`'s alerts
 * single out are red. */
export function ClientFeed({
  view,
  client,
  day,
}: {
  view: GameView;
  client: ClientView;
  day: number;
}) {
  const [filter, setFilter] = useState<FeedFilter>(NO_FILTER);
  const all = clientTransactions(view, client);
  const txns = filterFeed(client, all, filter);
  return (
    <section className="feed" aria-label="Transaction feed">
      <div className="feed-bar">
        <Filters options={filterOptions(view, client, all)} filter={filter} onChange={setFilter} />
      </div>
      {txns.length === 0 && <p className="hint">No matching payments</p>}
      <TxnTable view={view} transactions={txns} singled={singledOut(view, client.id, day)} />
    </section>
  );
}

/** One menu per filter, each offering only what the client's transactions have. */
function Filters({
  options,
  filter,
  onChange,
}: {
  options: ReturnType<typeof filterOptions>;
  filter: FeedFilter;
  onChange: (filter: FeedFilter) => void;
}) {
  const menu = (key: keyof FeedFilter, label: string, choices: [string, string][]) => (
    <label>
      {label}
      <select
        value={filter[key] ?? ""}
        onChange={(e) => onChange({ ...filter, [key]: e.target.value || null })}
      >
        <option value="">All</option>
        {choices.map(([value, text]) => (
          <option key={value} value={value}>
            {text}
          </option>
        ))}
      </select>
    </label>
  );
  return (
    <div className="feed-filters">
      {menu("direction", "Direction", [
        ["in", "In"],
        ["out", "Out"],
        ["own", "Own accounts"],
      ])}
      {menu(
        "format",
        "Format",
        options.formats.map((f) => [f, formatPayment(f)]),
      )}
      {menu(
        "currency",
        "Currency",
        options.currencies.map((c) => [c, c]),
      )}
      {menu(
        "counterparty",
        "Counterparty",
        options.counterparties.map((c) => [c.id, c.name]),
      )}
      {menu("alerted", "Alerts", [["alerted", "Alerted only"]])}
    </div>
  );
}
