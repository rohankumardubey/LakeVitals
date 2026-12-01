---
name: lakevitals-build
description: Implement a focused LakeVitals roadmap task in Rust, including metadata contracts, source adapters, CLI orchestration or reporting. Use for development in this repository; use lakevitals-health-check for diagnostic rule semantics.
---

# Build LakeVitals

Read `AGENTS.md`, `docs/ROADMAP.txt` and `docs/architecture.md` from the repository
root. The README is the public introduction, not a task tracker. These files,
the current user request and actual code determine scope; the original
conversation is not required.

## Choose the implementation boundary

Identify the requested milestone item and its observable acceptance criteria.
Inspect existing types and call sites before introducing new ones. The repository
uses one Cargo package with a model library; do not assume future modules exist.
When a task depends on an unfinished contract, implement the necessary contract
within the authorized scope or explain that dependency concretely.

## Preserve the architecture

- Keep storage/protocol details inside adapters; use normalized evidence for rules.
- Use a compatible source reader for consistent table snapshots. Include
  checkpoint/removal semantics and explicit unsupported-feature outcomes.
- Preserve units, provenance, absent values and assessment coverage in contracts.
- Keep time-dependent evaluation reproducible using caller-supplied scan time.
- Render JSON and HTML from the same assessment; do not recompute rule outcomes
  inside renderers. Escape source-provided text in HTML.
- Keep source access read-only. Add runtime dependencies when the task needs them,
  and record non-obvious compatibility decisions under `docs/decisions/`.

## Finish a usable increment

Validate behavior at its boundary: source fixtures for adapters, evidence and
missing-data cases for models, exit behavior for CLI work, and agreement between
assessment and output for renderers. Run the Rust checks in AGENTS.md.

Update README capability claims and task status in `docs/ROADMAP.txt` only for
verified work. Do not copy phase lists or checklists into the README.
Update `docs/ai-handoff.md` when the continuation point changes. Report the
resulting behavior, checks run, material limits and the next dependency without
claiming unfinished integrations work.
