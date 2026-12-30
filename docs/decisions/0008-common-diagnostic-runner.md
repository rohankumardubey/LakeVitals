# 0008: Common diagnostic execution over normalized snapshots

Status: accepted.

## Execution contract

`DiagnosticRunner` takes validated `RulePolicies` and an assessment instant.
`ScanConfig::rules()` exposes those policies directly. Rust callers can also
select policies constructed through the existing rule APIs. Config and policy
validation have their own typed errors before execution.

The runner accepts loaded snapshots or source failures supplied by the caller.
It preserves the request order and shares the same assessment time across
tables. Each loaded table uses one snapshot for all its rules. Within each
table the order is small files, update recency, then partitions, regardless of
the order of JSON fields. The runner performs no source reads or clock access.
`evaluate_snapshot` also supports callers that process snapshots individually.

## Coverage and failure

- An omitted policy disables its rule. It produces no result, no effective
  policy identity, and no skipped entry. A programmatic caller can select zero
  rules. An empty result by itself supplies no health evidence.
- A selected rule with insufficient or inapplicable evidence retains its own
  `NotAssessed` reason, such as unsupported commit metadata or an unpartitioned
  table. A partial assessment retains the rule's partial measurements and reason.
- Invalid evaluation input, arithmetic overflow, and assessment contract errors
  are typed diagnostic failures. Their payloads contain typed details and safe
  text. The failed rule retains its effective policy context and has no
  fabricated evidence, details, or findings. Other rules continue evaluating.
- A source-loading failure remains a table-level `ScanError`. Its table result
  lists the selected policy contexts as skipped checks and retains the sanitized
  source diagnostic.

## Result model

The runner fills the existing scan and table envelopes with `DiagnosticResult`
entries. Each entry holds the existing `CheckAssessment` and typed details for
the small-file profile, commit age, or partition profile. Original metadata
coverage and provenance survive. Future summary builders and report writers
can inspect these details directly.

The internal model moves to version 2 because the check error payload and
table failure shape changed. The configuration remains version 1. The future
report format has its own version. Standalone rule calls continue to expose
their specialized policy, result and error types.
