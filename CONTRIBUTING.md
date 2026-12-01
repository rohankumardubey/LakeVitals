# Contributing to LakeVitals

Read [README.md](README.md), [AGENTS.md](AGENTS.md), and
[architecture](docs/architecture.md) before choosing a task.

## Pick a focused task

Use an unchecked roadmap item. Open a feature issue with its milestone,
acceptance criteria and dependencies if coordination would help. Agree on shared
contracts before two contributors independently implement adapters and checks.

Suggested branches: `feat/snapshot-contract`, `feat/local-delta-reader`,
`fix/missing-statistics`, or `docs/usage`.

```sh
git switch -c feat/snapshot-contract
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --all-targets --locked
```

Keep PRs tied to one observable outcome. Include the problem, resulting behavior,
verification and material limits. Check off roadmap items only when their
acceptance criteria are met. Record changes to source support, assessment meaning
or architecture in a short decision document under `docs/decisions/`.

## Fixtures and reports

Use small, synthetic datasets with independently known expected results. Include
healthy controls, threshold boundaries and incomplete metadata for diagnostic
rules. Put future fixtures under `tests/fixtures/` when they actually exist.

Generated reports belong in the ignored `reports/` directory. Credentials and
private metadata stay outside Git. Reports must explain skipped checks and
partial failures rather than silently presenting an all-clear result.

## Using AI

See [the AI handoff](docs/ai-handoff.md). Include AGENTS.md and the relevant
project skill in your assistant's context. Review generated recommendations and
tests against the underlying metadata semantics before submitting a PR.

## Publishing

The project is at foundation stage, with Cargo publication disabled. Licensing,
package naming and release distribution remain roadmap decisions before public
release. Do not claim a supported integration until it has been validated.
