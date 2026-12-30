# Clean Money Moves

A browser game for practicing anti-money-laundering (AML) detection. In single player, you're a senior AML analyst with 5 escalated clients, and one of them is laundering money. You read KYC cards, alerts and real-looking transaction data from the IBM AMLworld HI-Small dataset, close the innocent clients and file a SAR on the launderer before they cash out, each with a reason.
**`docs/PRD.md` is the source of truth for requirements.** Defaults and review rulings that refine it are in `docs/DECISIONS.md`. Add a new one there only for a judgment call the code and tests don't already show, in a sentence or two; what a check does belongs in its code and tests, not restated there. Alternatives weighed and not chosen are in `docs/ALTERNATIVES.md`: read it only before reopening a ruling.
Before building a feature, read its section of `docs/DESIGN.md`: §2 player journey, §4 edge cases, §5 content and disguise, §6.1 state machine, §6.4 API, §6.5 view, §6.6 storage, §6.7 debrief, reason grading and LLM feedback. Open work is in GitHub issues.

## Dev plan (PRD §10, Phase 1 only)

1. Tech spike (§4.1): data findings and visualizations → `spike/FINDINGS.md`. **Checkpoint: review.** Done.
2. Scenario drafting (§4.2–4.3): 3 scenarios, reviewed, frozen, passing lint and heuristic baselines. Essentially done.
   Start from `spike/FINDINGS.md` and `docs/DECISIONS.md`. The picks, their drafts and the data export are in the private admin repository (`alemtani/clean-money-moves-admin`). **Scenario 28 goes first**: review, freeze, then design and build it end to end. The other two are reviewed later. 28's profiles are agreed; which of its six drafted clients the five-client game drops (DESIGN.md §2) and its debrief text are settled in its content review, before freeze (DECISIONS.md).
3. Design: architecture, data flow, and an end-to-end walkthrough with edge cases. **Checkpoint: design review.** Done: `docs/DESIGN.md` (designed around scenario 28).
4. Implementation: one scenario end to end, then the other two. ← **CURRENT STEP**. Plan in DECISIONS.md, "Implementation plan (step 4)": M0 contract (scenario types, fixture, `ts-rs` view types, private admin repo) → M1 core flow end to end on the fixture (tracks: data, Rust core, web, deploy) → M2 features in parallel → M3 content, freeze 28, then the other two.
   **M2 is done. The senior analyst game (PRD §3, DESIGN.md §2–§6) is in progress: its work is the open issues in the "Senior analyst" milestone, built as vertical slices in waves (tracking issue #91).** Each PR runs in a fresh session: take the issue you're given, branch from `main`, do its scope and open the PR with `Part of #<n>`.
5. Testing: unit tests, scenario lint, heuristic baselines, the Jev checks, and phone playtests.

Phase 2 (multiplayer) is context only. Don't build it.

## Hard rules

- Rust for everything authoritative: game logic, hidden information, scenario extraction and the axum JSON API. TypeScript (React) only for the browser app in `web/`, which displays and never decides. Python only in `spike/`, for throwaway analysis.
- Never commit `data/` (it's gitignored). Never commit secrets (`.env`, `kaggle.json`).
- Never commit real scenario files, their extractor config or the disguise seed to this public repository. They belong in the private admin repository (DESIGN.md §6.9). Tests use the hand-written fixture.
- Nothing public says anything about a ranked case's answer or clients: docs, code comments, commits, branch names, PRs, issues, screenshots and `pr-evidence`. Scenario 28 is guided practice, so it may be shown. Evidence from any other case goes to the user privately (DECISIONS.md, Architecture).
- Hidden information never reaches the browser before the debrief: the launderer, the `Is Laundering` labels, the cash-out day, each client's right decision and reason criteria, and future days' transactions and alert updates.
- Model calls happen only at game end: Jev grades the reasons, and one LLM call writes the debrief's feedback. No model call during gameplay.
- Architecture is proposed and agreed in the design review, not decided unilaterally.

## Working style

- Stop for review at each checkpoint above. Don't run ahead into the next step.
- Status lives on GitHub, not in files. Work items, open questions, bugs, playtest findings and a PR's follow-ups are issues, grouped by milestone. A PR names its issue with `Part of #<n>`, never a closing keyword: the issue closes once the change is live (DECISIONS.md, Verification). A PR leaves no follow-ups: anything that can be checked or fixed in the session, including on real scenario data loaded locally from the admin repository and never committed, is done before the PR. If something can't be, or a fix turns up a new problem, stop and raise it with the user before opening or merging the PR; an issue is filed only if the user agrees to defer it. Files hold only what stays true: requirements, design, rulings, how to run things, and code comments that describe the code, not the issue that asked for it. No file says what's done or next, except the step marker above and the README status line, which change only when a step or milestone finishes. A file that most PRs edit holds status; move that text to issues.
- The user owns the design; Claude owns the implementation. Before any code, the user approves: game flow and its state machine, functional and non-functional requirements (scoring included), which components exist and how they interact, and the contract between them, including who owns what (the backend decides and returns every fact; the frontend only chooses how to show them). Code structure, crates, internal types and the whole frontend are Claude's. A design question that turns up mid-work (a new state, an API field the design didn't foresee, an ambiguous requirement) is raised with the user like any other gap: never decided in a PR, never parked in an issue.
- Vertical slices: each PR is the least change, backend and frontend together, that can be fully validated end to end. No line budget; the diff touches nothing the slice doesn't need, existing code in the way is reshaped first in its own behaviour-neutral PR, and tests are DAMP. Raise a planned split with the user before starting, with its order and why. Prefer an established crate to hand-rolled code, and build nothing for a later PR ahead of time (DECISIONS.md, Verification).
- PRs are approved on evidence, not by reading the code: does the What / Why / How match the approved design, and is the Verification convincing. Frontend changes are judged by their screenshots. A contract change not backed by an approved design is a bug. Hidden-information risks stay guarded by the leak test and lint. When a PR uses a Rust idiom new to the codebase, its How names it in a sentence, for the user's learning; it never gates the PR.
- Pushed docs hold finalized context only: what was decided and why. No history of how we got there. The exception is a legitimate alternative that was viable but not chosen, recorded with its concrete pros and cons in `docs/ALTERNATIVES.md`.

## Definition of done

Rules in `docs/DECISIONS.md`, "Verification". In short:

- Red-green-refactor for `crates/*`: write the test, see it fail for the intended reason, make it pass, then refactor as its own step (own commit, tests unchanged and green) and record it in the PR's "Refactor" section. Expected values come from the fixture by hand, never from the code under test. Functions stay under 80 lines (`clippy.toml`).
- Before opening a PR, read the whole diff as a reviewer. Each branch states one rule, and cases that only happen to share a result stay separate. The PR's "Refactor" section says what that read found.
- Unit, integration (real HTTP, temp SQLite, fixture), the leak test and Playwright E2E as each applies. All CI checks green, including `cargo-mutants --in-diff` (no missed mutants) and coverage floors (`crates/game` ≥ 90%).
- Frontend changes: phone and desktop screenshots from the Playwright run, pushed to the orphan `pr-evidence` branch (folder named after the working branch) and embedded in the PR.
- Finish with a PR filled in from `.github/pull_request_template.md`: red run, green run, mutants, evidence, what wasn't verified. Never merge.
- After the merge: once its deploy succeeds, phone and desktop screenshots of the live app show the change to the reviewer, then the issue is closed with the deployed commit.

## Run / test / lint

- Spike: `cd spike && uv sync`, then `uv run jupyter lab` (or `uv run jupyter nbconvert --execute --to notebook --inplace <nb>.ipynb`).
- Data: HI-Small CSVs in `data/raw/` (see README).
- Rust (toolchain pinned in `rust-toolchain.toml`): `cargo test --workspace` (also regenerates the `ts-rs` types in `web/src/api/generated/`; commit them), `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`.
- Mutants: `git diff origin/main -- '*.rs' > target/pr.diff && cargo mutants --workspace --in-diff target/pr.diff`. Coverage: `cargo llvm-cov --workspace --json --summary-only --output-path target/cov.json && scripts/check-coverage.sh target/cov.json` (floors in `coverage-floors.json`).
- Server on the fixture: `SCENARIOS_DIR=<dir holding fixture/v1.json> DATABASE_PATH=<file> cargo run -p server` (`PORT`, default 8080; `METRICS_PORT` serves `/metrics`, unset by default; `TESTER_EMAILS` lists testers and `TEST_ACCOUNT_TOKEN` makes test accounts, which are testers and which the fixture needs, since a guest plays practice only (README); `OPENROUTER_API_KEY` grades reasons, `JEV_URL` and `JEV_TIMEOUT_SECS` override the Decisions API and its 60 s timeout; `GOOGLE_CLIENT_ID` and `GOOGLE_CLIENT_SECRET` turn on sign-in, and `GOOGLE_TOKEN_URL` overrides where codes are checked). Integration tests use the harness in `crates/server/tests/common/`.
- Container (DECISIONS.md, track D): `docker build -t ftml .`, then `docker run -p 8080:8080 -v "$PWD/fixtures/scenarios:/app/scenarios:ro" -v <dir>:/data ftml` serves the app at `/` and the API on the fixture. `WEB_DIR=<web/dist>` makes `cargo run -p server` serve a built app too. Deploy: `.github/workflows/deploy.yml` deploys `main` to Fly.io after CI; owner setup in the README.
- Jev checks (admin repository, PRD §6): `OPENROUTER_API_KEY=… cargo run -p jev --bin jev-check -- equal-suspicion <scenarios>/<id>/v<n>.json` calls Jev once and stores `v<n>.jev.json` beside it; `… jev-check -- reason-grading <file>` grades each client's sample reasons (one call each) into the same file; `cargo run -p jev --bin jev-check -- verify <files>` checks the stored results without a model call (admin CI).
- Web: `cd web && npm ci && npm run typecheck && npm test` (Vitest). Dev: run the server, then `API_PORT=<its port> npm run dev` (Vite proxies `/api`; `VITE_GOOGLE_CLIENT_ID` shows the sign-in button, `VITE_GOOGLE_AUTH_URL` overrides Google's page). E2E: `npm run e2e` (Playwright starts the server on the fixture, Vite and stubs of Jev and Google itself; in CI, `npx playwright install --with-deps chromium` first).
- Fixture: `fixtures/scenarios/fixture/v1.json`, with hand-worked expected values in `EXPECTED.md` next to it.
