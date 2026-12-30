import type { ReactNode } from "react";
import type { ClientView } from "../api/generated/ClientView";
import type { Currency } from "../api/generated/Currency";
import { MaybeTerm } from "../Term";
import { useLit } from "./lit";
import { expectedLines, kycHeadline } from "./kyc";

/** The client's KYC card: kind, category and accounts, description and expected
 * activity. `actions` sit under the card, beside the client they act on: the day's decision. */
export function ClientCard({
  client,
  home,
  actions,
}: {
  client: ClientView;
  home: Currency;
  actions?: ReactNode;
}) {
  const lit = useLit();
  return (
    <section aria-label="Client" className="client-card" {...lit("card")}>
      <h3>{client.name}</h3>
      <p className="kind">{kycHeadline(client)}</p>
      <p>{client.description}</p>
      <dl aria-label="Expected activity" className="expected">
        {expectedLines(client, home).map(([label, text]) => (
          <div key={label}>
            <dt>
              <MaybeTerm text={label} />
            </dt>
            <dd>{text}</dd>
          </div>
        ))}
      </dl>
      {actions}
    </section>
  );
}
