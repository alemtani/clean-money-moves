// The rules in short, what to look for, and the credits. Static text, the same for every case: it
// gives away nothing about any one of them (DECISIONS.md, Track C).

const RULES = [
  "Each day, look at every client, then keep watching, close or report each one.",
  "Check their money against their card.",
  "Alerts are leads, and many are false alarms.",
  "You get two reports, one per day.",
  "Every close and report needs a reason, and it counts towards your score.",
];

const LOOK_FOR = [
  "New payers who pay once and never come back.",
  "Money that comes in and soon goes out again.",
  "A change that lasts for days, not one busy day.",
  "Activity the client's card doesn't explain.",
];

/** One short page. `onClose` closes the pop-up it sits in. */
export function Help({ onClose }: { onClose: () => void }) {
  return (
    <div className="help">
      <h1>How to play</h1>
      <Bullets items={RULES} />
      <h2>What to look for</h2>
      <Bullets items={LOOK_FOR} />
      <Credits />
      <button onClick={onClose}>Close</button>
    </div>
  );
}

function Bullets({ items }: { items: string[] }) {
  return (
    <ul className="points">
      {items.map((item) => (
        <li key={item}>{item}</li>
      ))}
    </ul>
  );
}

function Credits() {
  return (
    <section className="credits" aria-label="Credits">
      <p>
        Payments: synthetic, from IBM's <a href="https://arxiv.org/abs/2306.16424">AMLworld</a>{" "}
        dataset (Altman et al., NeurIPS 2023), via{" "}
        <a href="https://www.kaggle.com/datasets/ealtman2019/ibm-transactions-for-anti-money-laundering-aml">
          Kaggle
        </a>
        , shared under <a href="https://cdla.dev/sharing-1-0/">CDLA-Sharing 1.0</a>.
      </p>
      <p>
        Alert rules: modelled on{" "}
        <a href="https://docs.oracle.com/en/industries/financial-services/ofs-analytical-applications/compliance-agent-cloud/25.05.01/ofsug/supported-scenarios.html">
          Oracle's monitoring scenarios
        </a>
        .
      </p>
      <p>Names and stories: invented.</p>
      <p>
        What the game keeps about you: <a href="/privacy.html">Privacy</a>.
      </p>
    </section>
  );
}
