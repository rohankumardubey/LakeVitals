# 0005: Explicit update-recency policy and assessment time

Status: accepted.

## Decision

Rule `updates.recency`, version `1`, evaluates the latest snapshot's complete
commit timestamp against a caller-supplied assessment instant. It performs no
source I/O and reads no clock. Metadata collection time is not assessment time.
Only the adapter's recorded commit timestamp is used, with its provenance;
file modification times and older commits are never substituted.

There is no default table cadence. A policy explicitly supplies either a positive
expected cadence in milliseconds or no cadence for an intentionally unconfigured
table. No cadence produces `NotAssessed`, including for static tables. It does
not produce a pass. Grace is a nonnegative overdue allowance in milliseconds;
grace without cadence is invalid. The policy constructor rejects an empty ID
and a cadence-plus-grace sum exceeding `u64::MAX`.

For complete timestamps at or before assessment time:

```text
age = assessment time - commit time
maximum age = expected cadence + grace
overdue = age > maximum age
```

Equality passes: at the deadline, an update is not yet overdue. Grace extends
this deadline only. It is not a clock-skew tolerance. Every complete future
commit timestamp, including one millisecond ahead, returns a typed `FutureCommit`
evaluation error with the measured lead. No future value is clamped to zero.
Review the supplied time and source clock before attempting another assessment.

Timestamps are signed epoch milliseconds. Nonnegative distances use unsigned
absolute difference after ordering the timestamps, so the full `i64::MIN` to
`i64::MAX` span is representable as `u64::MAX` without signed overflow. Durations
and thresholds remain exact integers; no wall-clock deadline is formed by
adding a duration to a signed timestamp.

## Evidence and coverage

Complete assessments record assessment/commit timestamps, commit age, expected
cadence, grace and maximum age, all with units and provenance. Policy identity
includes a deterministic revision of all effective settings, including severity.
The result retains the snapshot identity and explicit assessment instant.

Unavailable timestamps preserve their reason and produce `NotAssessed`. Partial
timestamps remain partial evidence with their original provenance and reason;
they produce neither a definitive age nor a full-table finding or pass. No
cadence takes precedence over timestamp inspection because the check is not
configured. In that case the result still records the effective policy context.
Other metadata fields, including file inventory, do not determine this check's
coverage. An empty table is evaluated if its commit timestamp is complete.

An overdue finding records measured age, cadence, grace, the exclusive maximum
age threshold and caller-selected severity. It recommends reviewing the table's
expected update schedule and upstream processes. Commit recency includes any
commit, including metadata-only maintenance. It does not measure event-time
freshness, ingestion delay, pipeline health or query performance.

## Integration boundary

Policy validation, evidence construction and pure evaluation have separate
modules, reusing the existing assessment contracts. Invalid policies and future
timestamps have typed errors rather than being mislabeled as source I/O errors.
Common multi-rule execution/error normalization remains a separate task.

The `check_recency` example accepts an explicit cadence (or `none`), grace and
assessment time. It exits zero for an evaluated result, including findings or
incomplete coverage, two for invalid arguments and one for execution failures.
These are example semantics, not the future scan command's exit-code contract.
