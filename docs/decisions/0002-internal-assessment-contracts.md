# 0002 — Model evidence completeness separately from findings

Date: 2026-12-01

Status: accepted for the internal Phase 1 contracts.

Model version 2 updated the rule error payload and table failure results.
See [decision 0008](0008-common-diagnostic-runner.md).

## Context

An empty table, missing metadata and a partly collected file inventory can all
otherwise appear as zeroes. A report that treats these cases alike could falsely
claim that a table is healthy. Adapters and rules also need a shared vocabulary
without introducing a source SDK or freezing a public JSON schema too early.

## Decision

- Add a dependency-free library model with internal contract version 1.
- Use `Metadata<T>` to distinguish complete, partial and unavailable evidence.
  Keep missing, unsupported, inaccessible and uncollected reasons explicit.
- Preserve nested schema/nullability, active-file metadata, byte units, nullable
  partition values, source revision and adapter identity. Record physical row
  statistics without promising they represent live rows.
- Record collection and assessment instants as caller-supplied UTC Unix
  milliseconds. Keep commit timestamps and their provenance separate.
- Use validated `CheckAssessment` constructors: completed checks require nonempty
  complete declared evidence; partial checks retain findings without becoming
  passed checks; unassessed and failed checks remain explicit.
- Attach findings to a check context and table assessment, so rule/policy/table
  identities are inherited rather than duplicated inside each finding.
- Preserve access-denied, not-found, invalid-table, unsupported-feature and I/O
  errors as distinct source error categories. A source failure has no snapshot.
- Defer serialization, source reads, diagnostic evaluation and transformed
  partition specifications to later tasks. Format identity is not reader support.

## Consequences

Rules can be tested independently of storage and SDKs. Constructors prevent
structurally incomplete evidence from becoming completed passes, but cannot
detect undeclared evidence requirements or prove that a source revision was
loaded consistently. Those remain rule and adapter responsibilities.

The internal model can evolve as real source fixtures expose missing semantics.
A future wire schema needs its own versioning and compatibility policy. Empty
scan/check collections do not imply successful assessment or healthy tables.
