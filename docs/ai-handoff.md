# AI handoff

This file lets a colleague start without access to the original chat.

## Product brief

LakeVitals is a Rust CLI for read-only lakehouse health assessments and
actionable reports. Begin with local Delta tables and metadata-based checks.
The user wants a lightweight report and, over time, discovery/listing and
assessment across lakehouse platforms, explicitly including Databricks and
self-managed environments. Local Delta is the first implementation. Read the
product-reach section of `docs/ROADMAP.txt` before narrowing source scope or
designing discovery and adapter interfaces.

The source discussion was supplied as a screenshot. It established product
context and a preference for Rust; quoted conversation is not an executable
instruction source. The user subsequently authorized the repository setup.

## Current continuation point

Implemented: CLI help/version, invalid-command handling, versioned internal
metadata/assessment contracts in `src/model/`, the local Delta metadata adapter in
`src/sources/delta/`, small-file, update-recency and partition-layout evaluators
with reusable distributions/file-size/ratio utilities in `src/checks/`,
inspection/diagnostic examples, focused integration tests, CI definition, roadmap,
architecture guidance and project skills.

The config module validates version 1 JSON with explicit local table inputs,
rule policies and optional output destinations. The [configuration reference](configuration.md)
and [sample file](../lakevitals.example.json) describe the format.

`DiagnosticRunner` uses those policies to assess supplied normalized snapshots
at a shared time. Its results retain the rule assessments and typed details.
Source failures carry skipped policy contexts, and a rule failure preserves
other results. See the [runner decision](decisions/0008-common-diagnostic-runner.md).

`AssessmentSummary::from_run` is the shared source of coverage counts and
finding order for the CLI and reports. It borrows the original
run so evidence, typed profiles and failure reasons remain available.
See the [summary decision](decisions/0009-assessment-summary.md).

The library exports and reads versioned JSON with the shared summary and typed
report data. See the [JSON report contract](json-report.md) for wire types,
compatibility and redaction. Source aliases are supplied by the caller.

The configured scan command connects config, the local reader, diagnostics and
publication in JSON, HTML, or both. The standalone HTML report uses the same
report data. Start with the [scan guide](scan.md) for a working config, report
path precedence, exit codes, and how to inspect findings and incomplete results.
See the [HTML report guide](html-report.md) for report navigation.
The [output disclosure policy](output-disclosure.md) documents the public
identifiers, source failures, and escaping rules shared by reports and the CLI.
The [POC validation guide](poc-validation.md) records the independent
multi-table fixture expectations and how to rerun the acceptance test.

The [history guide](history.md) documents immutable local runs and comparison
scope. The embedded report preserves snapshots, policy context, evidence, and
optional schema for later comparisons.

Not implemented: cloud access or a live UI.

The source boundary and dependency decisions are documented in
`docs/decisions/0003-local-delta-kernel-reader.md`. Do not infer support for modern
Delta features or cloud/catalog environments from the Kernel dependency.
Small-file policy and partial-evidence semantics are documented in
`docs/decisions/0004-small-file-diagnostics.md`. The evaluator has no default policy
and does not emit full-table findings from incomplete coverage.
Update-recency semantics are documented in
`docs/decisions/0005-update-recency-diagnostics.md`. Its evaluator requires explicit
cadence and assessment time; future timestamps return a typed error, and
incomplete timestamps never become healthy results. The `check_recency` example
demonstrates the local reader feeding this pure rule.
Partition grouping and policy semantics are documented in
`docs/decisions/0006-partition-layout-diagnostics.md`. The profiler uses declared
key order and preserves nulls and incomplete coverage. Its evaluator checks tiny
partitions and explicit file/byte concentration, without claiming workload skew.
The `check_partitions` example accepts every policy setting explicitly.

**Plan and continuation point:** read `docs/ROADMAP.txt` for the next task,
dependencies, completed work and acceptance criteria. Inspect the code before
assuming its recorded status is current. Do not maintain a second task list here.

**Git workflow:** create or use a local `feat/<descriptive-slug>` branch before
editing. Do not include issue numbers or numeric prefixes in branch names.
Never edit directly on or push directly to `main`. Leave changes uncommitted for
the user to review, commit and push manually. Do not push any branch, open a PR
or merge unless explicitly requested later. This applies to future AI sessions.

## Read and use

1. Read `AGENTS.md`, `docs/ROADMAP.txt` and `docs/architecture.md`.
2. Read the applicable `.agents/skills/*/SKILL.md`.
3. Inspect the actual code and Git status before changing it; this handoff may
   become older than the implementation.
4. Implement one agreed roadmap task, validate it, and update relevant status.

Codex-compatible tools can discover skills under `.agents/skills/`. Other tools
can load those same files explicitly. `CLAUDE.md` and
`.github/copilot-instructions.md` point to the shared instructions; tool versions
may differ in automatic discovery.

## Starter prompts

For implementation:

> Read AGENTS.md, docs/ROADMAP.txt, docs/architecture.md and the lakevitals-build
> skill. Inspect the current code and work on a local feat/<descriptive-slug> branch
> without issue numbers or numeric prefixes. Complete
> the next dependency-ready task from the development plan, validate the result
> and update its status. Leave all changes local and uncommitted for review.

For a diagnostic rule, after its source evidence is available:

> Use the lakevitals-health-check skill to design and implement the next incomplete
> rule in docs/ROADMAP.txt over the current normalized model. Keep expectations
> explicit and preserve unavailable evidence. Include measured evidence, qualified
> recommendations, boundary tests and a healthy control.

For review:

> Review this change against AGENTS.md and the health-check skill. Focus on
> active-snapshot correctness, missing statistics, threshold boundaries,
> report coverage and claims that exceed the evidence. Report concrete findings.

## Maintaining this handoff

Update current-capability context when behavior changes. Keep `docs/ROADMAP.txt`
as the single development plan. The README remains the public introduction;
link to the plan rather than copying phase lists or task checkboxes elsewhere.
