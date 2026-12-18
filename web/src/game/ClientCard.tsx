import type { ReactNode } from "react";
import type { ClientView } from "../api/generated/ClientView";
import type { Currency } from "../api/generated/Currency";
import { expectedLines, kycHeadline } from "./kyc";

/** The client's KYC card: kind, category and accounts, description, expected activity, word on
 * the street. `actions` sit under the card, beside the client they act on (C3's File SAR; M2's
 * tools). */
export function ClientCard({
  client,
  home,
  cleared,
  actions,
}: {
  client: ClientView;
  home: Currency;
  cleared: boolean;
  actions?: ReactNode;
}) {
  return (
    <section aria-label="Client" className="client-card">
      <h3>{client.name}</h3>
      {cleared && <p className="cleared-mark">Cleared by your SAR</p>}
      <p className="kind">{kycHeadline(client)}</p>
      <p>{client.description}</p>
      <dl className="expected" aria-label="Expected activity">
        {expectedLines(client, home).map(([label, value]) => (
          <div key={label}>
            <dt>{label}</dt>
            <dd>{value}</dd>
          </div>
        ))}
      </dl>
      <p>
        <strong>Word on the street:</strong> {client.word_on_street}
      </p>
      {actions}
    </section>
  );
}
