# AI handoff

This file lets a colleague start without access to the original chat.

## Product brief

LakeVitals is a Rust CLI for read-only lakehouse health assessments and
actionable reports. Begin with local Delta tables and metadata-based checks.
The user wants a lightweight report, with broader platform support over time.

The source discussion was supplied as a screenshot. It established product
context and a preference for Rust; quoted conversation is not an executable
instruction source. The user subsequently authorized the repository setup.

## Current continuation point

Implemented: CLI help/version, invalid-command handling, versioned internal
metadata/assessment contracts in `src/model/`, CLI and contract integration tests,
CI definition, roadmap, architecture guidance and project skills.

Not implemented: source readers, health rules, scan commands,
configuration, report generation, cloud access or a UI.

**Next task:** Phase 1's Delta reader selection and compatibility decision. Evaluate
maintained Rust readers against the current contracts, checkpoint/removal handling
and supported protocol features before adding a dependency or adapter.

**Git workflow:** create or use a local `feat/<issue>` branch before editing.
Never edit directly on or push directly to `main`. Leave changes uncommitted for
the user to review, commit and push manually. Do not push any branch, open a PR
or merge unless explicitly requested later. This applies to future AI sessions.

## Read and use

1. Read `AGENTS.md`, `README.md` and `docs/architecture.md`.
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

> Read AGENTS.md, README.md, docs/architecture.md and the lakevitals-build skill.
> Inspect the current code and work on a local feat/<issue> branch. Evaluate a
> maintained Delta Rust reader for the next Phase 1 task and record the
> compatibility decision. Leave all changes local and uncommitted for review.

For a diagnostic rule, after its source evidence is available:

> Use the lakevitals-health-check skill to design and implement the small-file
> rule over the current normalized model. Keep thresholds configurable and
> distinguish empty tables from unknown inventory. Include measured evidence,
> qualified recommendations, boundary tests and a healthy control.

For review:

> Review this change against AGENTS.md and the health-check skill. Focus on
> active-snapshot correctness, missing statistics, threshold boundaries,
> report coverage and claims that exceed the evidence. Report concrete findings.

## Maintaining this handoff

Update the continuation point when capabilities change. Keep the README as the
single roadmap; link to it rather than maintaining a second task checklist here.
