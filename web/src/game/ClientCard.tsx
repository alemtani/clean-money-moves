import { Fragment, type ReactNode } from "react";
import type { ClientView } from "../api/generated/ClientView";
import type { Currency } from "../api/generated/Currency";
import { MaybeTerm, Term } from "../Term";
import { useLit } from "./lit";
import { expectedLines, kycHeadline } from "./kyc";

/** The client's KYC card: kind, category and accounts, description, expected activity (folded),
 * word on the street. `actions` sit under the card, beside the client they act on: the day's
 * decision. */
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
      {/* Folded, so the card stays short; once opened it stays open across tabs, to compare. */}
      <details className="expected">
        <summary>Expected activity</summary>
        <dl aria-label="Expected activity">
          {expectedLines(client, home).map(([label, values]) => (
            <div key={label}>
              <dt>
                <MaybeTerm text={label} />
              </dt>
              <dd>
                {values.map((value, i) => (
                  <Fragment key={value}>
                    {i > 0 && ", "}
                    <MaybeTerm text={value} />
                  </Fragment>
                ))}
              </dd>
            </div>
          ))}
        </dl>
      </details>
      <p>
        <strong>
          <Term word="Word on the street" />:
        </strong> {client.word_on_street}
      </p>
      {actions}
    </section>
  );
}
