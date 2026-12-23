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
        You're the senior analyst. Five clients have been escalated to you, and one of them is
        laundering money for a syndicate. Find them before the money's gone.
      </p>
      <Fold title="How to play" open>
        <Points points={HOW_TO_PLAY} />
      </Fold>
      <ReadingATransaction />
    </>
  );
}

/** The example transaction and what each of its fields means, folded. */
export function ReadingATransaction() {
  return (
    <Fold title="Reading a transaction">
      <ExampleTransaction />
      <Points points={READING} />
    </Fold>
  );
}

export const HOW_TO_PLAY: Point[] = [
  ["You're the senior analyst.", "Five clients were escalated to you. One is laundering money."],
  ["One day at a time.", "The case opens with its first days in. Read each tab, then press End day."],
  [
    "Start from the KYC card.",
    "What the client told the bank to expect. A mismatch is a clue. To close, name exactly what " +
      "matches it.",
  ],
  ["EDD, Close or SAR.", "EDD keeps watching. Close clears, SAR accuses: each needs a reason."],
  ["One SAR a day, two in all.", "The answer comes next morning. Wrong: that client is cleared."],
  [
    "Never close the launderer.",
    "They get away, and nothing tells you: a close is silent until the game ends.",
  ],
  ["Alerts are leads, not answers.", "Most are false alarms, and laundering can go unalerted."],
  ["You only see your bank.", "The graph shows who pays and gets paid, through any day you pick."],
  ["The clock is hidden.", "The launderer cashes out at some point, so act early."],
  ["The score.", "Catch the launderer early, on your first SAR. Close the rest early, rightly."],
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
      <Fold title="Signs a client is fine to close">
        <p>
          Most closes come down to "it's what their card expects". That alone isn't a reason: say
          what matches.
        </p>
        <Points points={FINE_TO_CLOSE} />
      </Fold>
      <Fold title="Tips">
        <Points points={TIPS} />
      </Fold>
    </>
  );
}

const RED_FLAGS: Point[] = [
  ["A change against their own normal.", "Compare a client with their earlier days and card."],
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
  ["An alert.", "A lead, not a verdict: most are false alarms. Do the card or history explain it?"],
  ["No alerts.", "A quiet client isn't a clean one: laundering can go unalerted."],
];

const FINE_TO_CLOSE: Point[] = [
  ["Say exactly what matches.", "The counterparties, amounts, formats or currency on the card."],
  ["The same counterparties.", "Regulars they've paid or been paid by from day 1, not strangers."],
  ["Steady amounts.", "Much the same sums, on the same kind of day, again and again."],
  ["A one-off that stays put.", "A single busy day, and the money doesn't move on afterwards."],
  ["Every alert explained.", "Each alert has a reason in the card or the history, not a hunch."],
];

const TIPS: Point[] = [
  ["Day 1 is a baseline.", "Everyone is new, so nothing can stand out yet."],
  ["Watch the weekday.", "Some businesses trade seven days a week, some shut at weekends."],
  ["Close for a reason.", "Say what explains the activity, not that it looks quiet or normal."],
  ["SAR for a reason.", "Say what changed, since when, and where the money went."],
  ["Early and right.", "An early close scores more, with a right reason: the debrief grades it."],
];

function LearnMore() {
  return (
    <>
      <Fold title="Glossary">
        <Points points={GLOSSARY} />
      </Fold>
      <Fold title="Alert rules">
        <p>
          The bank runs the same rules on every client in every case. Each alert states what it
          measured against the rule's threshold. Ordinary businesses set them off every day.
        </p>
        <Points points={ALERT_RULES} />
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
  ["KYC.", "Know your customer: who a client is, and the activity they told the bank to expect."],
  ["Alert.", "A lead from the bank's monitoring, raised when a rule's threshold is passed."],
  [
    "CDD.",
    "Customer due diligence: the checks a bank runs on every client. Who they are, where their " +
      "money comes from and what activity to expect. The KYC card is its record.",
  ],
  [
    "EDD.",
    "Enhanced due diligence: a closer look at a client who seems higher risk. The bank asks for " +
      "more, such as documents, the source of funds or what a payment was for, and watches the " +
      "account closely. Here, keeping the case open to watch another day.",
  ],
  ["Close.", "Ending a client's case as innocent, with a reason."],
  ["SAR.", 'Suspicious activity report. Here, filing one means "this client is the launderer".'],
  ["Cleared.", "A client a SAR showed to be innocent."],
  ["Launderer.", "The one client in five whose activity includes laundering."],
  ["Cash-out.", "When the launderer's scheme completes and the money is gone."],
  ["Bracket.", "Your score's band, set by when, and on which SAR, you catch the launderer."],
  ["Counterparty.", "The other side of a payment."],
  ["Word on the street.", "A rumour about a client's reputation. Not evidence."],
];

// What each rule measures and why banks run it. The thresholds live with the rules and show on each
// alert, so none is repeated here.
const ALERT_RULES: Point[] = [
  [
    "Rapid movement of funds.",
    "Most of the money in goes out again within days. A launderer's account is a stop on the way.",
  ],
  [
    "Funnel in.",
    "Many senders within a few days, most of them new. Money gathered from many sources.",
  ],
  [
    "Funnel out.",
    "Many recipients within a few days, most of them new. Money spread out to blur its trail.",
  ],
  [
    "Activity above expected profile.",
    "A day's money in or out well above the KYC card. The card is the client's word on normal.",
  ],
  [
    "Change from previous activity.",
    "A day's volume several times the client's average so far. A sudden change is worth a look.",
  ],
  [
    "Same or similar amounts.",
    "Several payments of nearly the same size within days. One sum can be broken into pieces.",
  ],
  ["Round amounts.", "Several payments in whole thousands within days. Real bills rarely are."],
  [
    "Foreign activity.",
    "A day's foreign-currency volume several times the usual. Borders hide money's trail.",
  ],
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
  ["Bipartite.", "One group of accounts pays another group, many to many."],
  ["Random.", "Money hops from account to account with no fixed shape."],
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
    "real EDD asks the client for documents and explanations. Here every client was escalated " +
      "for a closer look, so you already see all their activity: EDD means watching another day.",
  ],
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
