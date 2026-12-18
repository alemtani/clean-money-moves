// What the game is, how to play, the words it uses, and where its data comes from. Static text,
// the same for every case: it gives away nothing about any one of them (DECISIONS.md, Track C).
import { type ReactNode, useState } from "react";

type Point = [string, string];

const PAGES = ["Getting started", "Strategy", "Learn more", "Acknowledgments"] as const;
type Page = (typeof PAGES)[number];

/** A section that opens on a tap, closed unless `open`. */
export function Fold({
  title,
  open,
  children,
}: {
  title: string;
  open?: boolean;
  children: ReactNode;
}) {
  return (
    <details open={open}>
      <summary>{title}</summary>
      {children}
    </details>
  );
}

/** A bold key point and a sentence about it, one per line. */
export function Points({ points }: { points: Point[] }) {
  return (
    <ul className="points">
      {points.map(([point, sentence], i) => (
        <li key={i}>
          <strong>{point}</strong> {sentence}
        </li>
      ))}
    </ul>
  );
}

/** Help's pages, one at a time, chosen from its menu. `onClose` closes the pop-up it sits in. */
export function Help({ onClose }: { onClose: () => void }) {
  const [page, setPage] = useState<Page>("Getting started");
  const [menu, setMenu] = useState(false);
  const choose = (next: Page) => {
    setPage(next);
    setMenu(false);
  };
  return (
    <div className="help">
      <p className="inline-row">
        <button className="secondary" onClick={onClose}>
          Close
        </button>
        <button aria-label="Help menu" aria-expanded={menu} onClick={() => setMenu(!menu)}>
          ☰
        </button>
      </p>
      {menu && (
        <nav aria-label="Help menu">
          <ul className="menu">
            {PAGES.map((p) => (
              <li key={p}>
                <button aria-current={p === page ? "page" : undefined} onClick={() => choose(p)}>
                  {p}
                </button>
              </li>
            ))}
          </ul>
        </nav>
      )}
      <h1>{page}</h1>
      {page === "Getting started" && <GettingStarted />}
      {page === "Strategy" && <Strategy />}
      {page === "Learn more" && <LearnMore />}
      {page === "Acknowledgments" && <Acknowledgments />}
    </div>
  );
}

function GettingStarted() {
  return (
    <>
      <p>
        You're a banker with five clients. One is laundering money for a syndicate. Find them before
        the money's gone.
      </p>
      <Fold title="How to play" open>
        <Points points={HOW_TO_PLAY} />
      </Fold>
      <Fold title="Reading a transaction">
        <ExampleTransaction />
        <Points points={READING} />
      </Fold>
    </>
  );
}

export const HOW_TO_PLAY: Point[] = [
  ["One day at a time.", "The case opens at the end of day 2. Read each tab, then press End day."],
  ["Start from the KYC card.", "What the client told the bank to expect. A mismatch is a clue."],
  ["You only see your bank.", "Payments at other banks are out of sight, as at a real bank."],
  ["File a SAR to accuse.", "One a day, two in all. Add why you think so."],
  ["The answer comes next morning.", "Wrong, and that client is cleared and you lose a SAR."],
  ["The clock is hidden.", "The launderer cashes out at some point, so act early."],
  ["The debrief teaches.", "Win or lose: who it was, the whole money trail, and feedback."],
];

const READING: Point[] = [
  ["From, To.", "One side is always your client. (same account) means the money stayed put."],
  [
    "Paid, Received.",
    "Each in its own currency, with a rough US dollar value under any not in dollars.",
  ],
  ["FX.", "Not in your bank's home currency, named at the top of the case."],
  ["Format.", "How the money moved: see Learn more."],
  ["Reference.", "Typed by the payer and unchecked: what they claim, not what happened."],
];

function ExampleTransaction() {
  return (
    <div className="table-scroll">
      <table>
        <caption>Example transaction</caption>
        <thead>
          <tr>
            <th>Day</th>
            <th>Time</th>
            <th>From</th>
            <th>To</th>
            <th>Paid</th>
            <th>Received</th>
            <th>Format</th>
            <th>Reference</th>
          </tr>
        </thead>
        <tbody>
          <tr>
            <td>3</td>
            <td>09:14</td>
            <td>Penny Lane Bakery</td>
            <td>Hollis Flour Mills</td>
            <td className="amount">
              £1,240.00<span className="sub">≈ US$1,550.00</span>
            </td>
            <td className="amount">
              £1,240.00<span className="sub">≈ US$1,550.00</span>
            </td>
            <td>ACH</td>
            <td>INV 2210 FLOUR</td>
          </tr>
        </tbody>
      </table>
    </div>
  );
}

function Strategy() {
  return (
    <>
      <p>A red flag is rarely one payment. It's a change in how a client behaves.</p>
      <Fold title="Red flags" open>
        <Points points={RED_FLAGS} />
      </Fold>
      <Fold title="Traps: suspicious-looking, often innocent">
        <Points points={TRAPS} />
      </Fold>
      <Fold title="Tips">
        <Points points={TIPS} />
      </Fold>
    </>
  );
}

const RED_FLAGS: Point[] = [
  ["A change against their own normal.", "Compare a client with their earlier days."],
  ["One-off counterparties.", "New payers who pay once and never return, from many banks."],
  ["Money that moves on.", "What comes in soon goes out again, and little stays."],
  ["It lasts.", "The change carries on over several days, not a one-day spike."],
];

const TRAPS: Point[] = [
  ["High volume.", "Some businesses just move a lot of money."],
  ["Lots of cash.", "Pubs, cafés and market stalls take cash every day."],
  ["Many counterparties.", "A shop or club deals with lots of people. Are they regulars?"],
  ["A one-day burst of new senders.", "A ticket sale or fundraiser. Does it carry on?"],
  ["Foreign currency.", "Importers and travel firms pay abroad as a matter of course."],
  ["Rumours.", "Word on the street is reputation, not evidence. Every client has some."],
];

const TIPS: Point[] = [
  ["Day 1 is a baseline.", "Everyone is new, so nothing can stand out yet."],
  ["Watch the weekday.", "Some businesses trade seven days a week, some shut at weekends."],
  ["Give a reason.", "Say what changed and since when: the debrief gives feedback on it."],
];

function LearnMore() {
  return (
    <>
      <Fold title="Glossary">
        <Points points={GLOSSARY} />
      </Fold>
      <Fold title="Payment formats">
        <Points points={FORMATS} />
      </Fold>
      <Fold title="Laundering patterns">
        <Points points={PATTERNS} />
      </Fold>
      <Fold title="How this differs from a real bank">
        <Points points={DIFFERENCES} />
      </Fold>
      <Fold title="Future extensions">
        <p>Ideas we'd like to add next:</p>
        <Points points={EXTENSIONS} />
      </Fold>
    </>
  );
}

const GLOSSARY: Point[] = [
  ["AML.", "Anti-money laundering."],
  ["SAR.", 'Suspicious activity report. Here, filing one means "this client is the launderer".'],
  ["Cleared.", "A client a SAR showed to be innocent."],
  ["Cash-out.", "When the launderer's scheme completes and the money is gone."],
  ["Counterparty.", "The other side of a payment."],
  ["Word on the street.", "A rumour about a client's reputation. Not evidence."],
];

const FORMATS: Point[] = [
  ["ACH.", "An everyday electronic bank transfer, for wages, bills and suppliers."],
  ["Wire.", "A single bank-to-bank transfer, often abroad, for larger or urgent payments."],
  ["Cheque.", "A written order to the payer's bank to pay someone."],
  ["Cash.", "Notes and coins. The bank sees the amount and little else."],
  ["Credit card.", "A card payment to a business."],
  ["Bitcoin.", "A cryptocurrency payment through an exchange."],
  ["Reinvestment.", "Money moved within a client's own account, such as into savings."],
];

const PATTERNS: Point[] = [
  ["Fan-in.", "Many senders pay into one account."],
  ["Fan-out.", "One account pays out to many recipients."],
  ["Gather-scatter.", "Money fans in to one account, then fans out from it."],
  ["Scatter-gather.", "Money is split across many accounts, then gathered into one."],
  ["Cycle.", "Money goes round several accounts and comes back to where it started."],
  ["Stack.", "Money passes through layer after layer of accounts."],
];

const DIFFERENCES: Point[] = [
  ["Real:", "you see only your bank's side, with unchecked references."],
  [
    "Simplified:",
    "a real SAR reports a suspicion, with no limit. Here it accuses, and you get two.",
  ],
  ["Simplified:", "a bank rarely hears back on a SAR. Here you learn the next morning."],
  ["Simplified:", "here exactly one of five is laundering. In real life, often none is."],
  [
    "Simplified:",
    "a real KYC file states expected activity a month. Here it's a day, to fit the game's days.",
  ],
];

const EXTENSIONS: Point[] = [
  ["Cash reports.", "Country rules like the US CTR, and catching cash split to dodge them."],
  ["Sharing suspicion.", "SARs that reach the other banks a launderer uses."],
  ["Case notes.", "Your own notes on each client, to build your SAR on."],
  ["Multiplayer.", "Play against friends."],
];

function Acknowledgments() {
  return (
    <>
      <p>
        The transactions come from IBM's AMLworld synthetic dataset (HI-Small): E. Altman et al.,{" "}
        <a href="https://arxiv.org/abs/2306.16424">
          "Realistic Synthetic Financial Transactions for Anti-Money Laundering Models"
        </a>
        , NeurIPS 2023. It's computer-generated, so no real person's payments are shown. The data is
        published on{" "}
        <a href="https://www.kaggle.com/datasets/ealtman2019/ibm-transactions-for-anti-money-laundering-aml">
          Kaggle
        </a>{" "}
        under the{" "}
        <a href="https://cdla.dev/sharing-1-0/">Community Data License Agreement – Sharing 1.0</a>,
        and the data the game shows is shared under the same licence.
      </p>
      <p>
        Names, banks, account numbers, references and stories are invented for the game. Some names
        are parodies of well-known ones; none refers to a real person or business.
      </p>
    </>
  );
}
