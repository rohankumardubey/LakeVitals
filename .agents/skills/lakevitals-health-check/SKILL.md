---
name: lakevitals-health-check
description: Design, implement or review evidence-backed LakeVitals diagnostic rules, thresholds, recommendations and assessment coverage. Use for health-check correctness rather than general repository scaffolding.
---

# Design or review a LakeVitals health check

Read `AGENTS.md`, the relevant task in `docs/ROADMAP.txt`, `docs/architecture.md`
and the current model/check code. Apply the requested rule to normalized metadata;
do not add source reads to rule logic.

## Establish the measurement

Define the rule ID, required evidence, units, denominator, applicability,
configurable thresholds and expected outcome at threshold equality. Keep zero,
unknown, unsupported and partially collected evidence separate.

For time-based rules use the supplied assessment time and an explicit table
cadence. Commit recency alone is not event-time freshness. For small-file rules,
use active files and report count/byte coverage; do not prescribe a universal
optimal file size. For partition rules, file/byte imbalance is not proof of
workload skew. Schema comparisons require comparable snapshots and a baseline.

## Produce an actionable finding

Include observation, measured evidence, threshold, qualified impact, action and
limitations. A severity describes the issue; it does not describe assessment
completeness. Mark unavailable checks as not assessed and incomplete checks as
partial when their partial evidence remains usable. Never turn missing metadata
into a pass, or invent query latency, savings or confidence percentages.

Recommend review of compaction or maintenance when justified, but do not execute
source changes. Cleanup advice must mention relevant retention/recovery
preconditions. Avoid platform-specific commands when the platform is unknown.

## Validate semantics

Use synthetic cases with independently known evidence: a healthy control,
threshold boundaries, an empty table, absent metadata, partial coverage and
an unsupported capability. For time-dependent rules include deterministic clock
boundaries. Check the finding's evidence against its conclusion, not just the
presence of a message. Run required checks from AGENTS.md for code changes.

For review-only tasks, report concrete correctness problems with file references;
do not modify code unless the request includes repairs.
