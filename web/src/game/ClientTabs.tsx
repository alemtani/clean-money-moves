import type { ClientId } from "../api/generated/ClientId";
import type { ClientView } from "../api/generated/ClientView";

/** One tab per open client, in the view's order, each marked with today's close or SAR if it has
 * one. Switching tabs is display only: no request. */
export function ClientTabs({
  clients,
  marks,
  open,
  onOpen,
}: {
  clients: ClientView[];
  marks: Partial<Record<ClientId, string>>;
  open: ClientId;
  onOpen: (client: ClientId) => void;
}) {
  return (
    <div role="tablist" aria-label="Clients" className="tabs">
      {clients.map((c) => (
        <button
          key={c.id}
          role="tab"
          id={`tab-${c.id}`}
          aria-selected={c.id === open}
          aria-controls="client-panel"
          onClick={() => onOpen(c.id)}
        >
          {c.name}
          {marks[c.id] !== undefined && <span className="decision-mark"> · {marks[c.id]}</span>}
        </button>
      ))}
    </div>
  );
}
