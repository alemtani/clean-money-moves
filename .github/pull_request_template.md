## What

<!-- One or two sentences: what changes for the player or the system. -->

## Why

<!-- The approved PRD / DESIGN.md / DECISIONS.md sections this implements, linked. -->

## How

<!-- The approach in a few sentences. Contract: "none", or what changed in the API types and the design section that approved it. Name any Rust idiom new to the codebase in one sentence. Size: lines of non-test code / diff in all, excluding generated files and test data (budget about 400 / 800); if over, why it couldn't be split. -->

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
