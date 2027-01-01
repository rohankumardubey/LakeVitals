# Contributing to LakeVitals

Read [README.md](README.md), [AGENTS.md](AGENTS.md), the
[development plan](docs/ROADMAP.txt), and
[architecture](docs/architecture.md) before choosing a task.

## Pick a focused task

Use an incomplete task from `docs/ROADMAP.txt`. Open a feature issue with its task
ID, acceptance criteria and dependencies if coordination would help. Agree on shared
contracts before two contributors independently implement adapters and checks.

Work locally on `feat/<descriptive-slug>` before editing, such as
`feat/metadata-contracts` or `feat/local-delta-reader`. Keep branch names free of
issue numbers and numeric prefixes; reference the issue in the PR description. Never edit
directly on `main` or push directly to it. AI assistants must leave changes
uncommitted and must not push, open PRs or merge; the user reviews, commits and
pushes manually unless they explicitly request a different action later.

```sh
git switch -c feat/snapshot-contract
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --all-targets --locked
```

Keep PRs tied to one observable outcome. Include the problem, resulting behavior,
verification and material limits. Check off tasks in `docs/ROADMAP.txt` only when
their acceptance criteria are met. Record changes to source support, assessment meaning
or architecture in a short decision document under `docs/decisions/`.

When an AI assistant completes the code changes for a PR, its final response
must end with a ready-to-paste PR title and description covering the complete
branch scope, validation and material limitations. The user submits it manually;
see [the completion handoff instructions](AGENTS.md#completion-handoff-user-preference).

## Code quality

Follow the [code quality and architecture standards](AGENTS.md#code-quality-and-architecture--user-preference).
Keep components in cohesive modules, reuse domain logic, and keep the CLI thin.
Apply SOLID, DRY, KISS and YAGNI with idiomatic Rust and justified abstractions.
Review coupling, public contracts, error handling and extensibility alongside
correctness. The POC should establish maintainable foundations for a future
community project.

## Fixtures and reports

Use small, synthetic datasets with independently known expected results. Include
healthy controls, threshold boundaries and incomplete metadata for diagnostic
rules. Put future fixtures under `tests/fixtures/` when they actually exist.
The [POC validation guide](docs/poc-validation.md) shows how to reproduce and
inspect a complete scan of the synthetic tables.

Generated reports belong in the ignored `reports/` directory. Credentials and
private metadata stay outside Git. Reports must explain skipped checks and
partial failures rather than silently presenting an all-clear result.

## Using AI

See [the AI handoff](docs/ai-handoff.md). Include AGENTS.md and the relevant
project skill in your assistant's context. Review generated recommendations and
tests against the underlying metadata semantics before submitting a PR.

## Publishing

The project is in early development, with Cargo publication disabled. Licensing,
package naming and release distribution remain roadmap decisions before public
release. Do not claim a supported integration until it has been validated.
