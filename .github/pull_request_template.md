## Review guide

<!-- The few decisions or risky spots worth reading, with file and line, and what can be skipped (helpers, test plumbing, refactors). Size: lines of non-test code / lines of diff in all, excluding generated files and test data (budget about 400 / 800, DECISIONS.md, Verification); if over, why it couldn't be split. -->

## What and why

<!-- One or two sentences. Link the PRD / DESIGN.md / DECISIONS.md sections this implements. -->

## Verification

### Red

<!-- Tests written first and seen failing for the intended reason: test names and a trimmed failure output. -->

### Green

<!-- The commands run and their result (tests, clippy, coverage, mutants). -->

### Refactor

<!-- What was cleaned up after green (duplication, long functions, names, test helpers), with the commit. Tests stay green and keep their expected values; call out any deliberate API change. If nothing needed it, say why. -->

### Mutants

<!-- `cargo-mutants --in-diff` result. List each `#[mutants::skip]` added and why the mutant is equivalent. -->

### Visual evidence

<!-- Frontend changes only: phone and desktop screenshots from the Playwright run, embedded from the `pr-evidence` branch; link the CI artifact for videos. -->

### Not verified

<!-- "Nothing", or only what the user agreed to defer, with its issue. Anything else is finished before the PR or raised with the user first. -->
