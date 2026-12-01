# Architecture direction

Status: proposed structure for the POC. Only `src/main.rs` and CLI integration
tests exist today. The modules below should be introduced as behavior arrives.

## Data flow

```text
CLI + policy
    │
    ▼
Source adapter ── consistent metadata snapshot + available capabilities
    │
    ▼
Normalized snapshot ── source identity, schema, active files, partitions, timing
    │
    ▼
Deterministic rules ── evidence + thresholds + outcome + recommendation
    │
    ▼
Assessment ── findings + coverage + partial failures + versions
    │
    ├── JSON renderer
    └── HTML renderer
```

## Boundaries

| Component | Owns | Does not own |
| --- | --- | --- |
| CLI | Arguments, configuration, orchestration, output paths and exit codes | Source protocol parsing |
| Source adapter | Compatible snapshot loading and source-specific capability detection | Rule thresholds or report presentation |
| Model | Normalized evidence, identities, units, versions and missing-data states | Cloud SDK objects |
| Checks | Pure evaluation of evidence against policies | Network access, mutation or HTML |
| Report | Rendering the same assessment into JSON and HTML | Recomputing health findings |

Likely future modules within the initial package: `model`, `sources`, `checks`,
`report`, and `config`. Avoid empty abstractions before implementation needs them.

## Contract requirements for Phase 1

Design the actual types as the first implementation task. Preserve these meanings:

- Snapshot identity: table identity/location as appropriate, format, version or
  equivalent consistent source reference, collection time and adapter version.
- Inventory: schema, partition specification, active files and byte units.
  Distinguish unknown values from known zeroes.
- Timing: commit/update timestamp and its provenance when available; assessment
  time supplied by the caller. Event-time freshness is a separate capability.
- Capabilities: what was available, unsupported, inaccessible or incomplete.
- Finding: stable rule ID, table identity, severity, observation, evidence,
  threshold/policy, qualified impact, action and limitations.
- Assessment outcome: passed, finding, not assessed, partial or error, with a
  reason. Severity and assessment completeness are separate dimensions.
- Report envelope: schema version, tool version, policy identity, scan time,
  tables requested/assessed, findings and explicit per-table/check coverage.

Do not freeze a public JSON schema before validating these contracts on fixtures.
Once released, version schema changes and reject incompatible comparisons.

## Delta reader boundary

Use a maintained compatible reader after evaluating its supported protocol
features. Reconstruct the active snapshot, including checkpoints and removals;
do not count every Parquet file in a directory or sum only the latest JSON log.
Record unsupported feature errors rather than parsing past them.

The POC reads local tables. A future adapter may need catalog or platform APIs
for managed tables without direct storage access. Generic format support alone
does not imply support for every platform's authentication or table features.

## Assessment interpretation

Small files and partition imbalance are layout signals, not measured query
latency. Thresholds depend on workload and should be configurable. Update-recency
findings require an explicit cadence; an old table can be intentionally static.
Incomplete statistics must not yield exact row or null-count claims.

Source-derived content is untrusted. HTML reports must escape names, paths,
comments and other strings. Diagnostics must avoid exposing credentials. Reports
should make raw locations optional or redacted when sharing would expose details.

## Future decisions

Reader library, configuration format, JSON contract, HTML template engine,
scan-history format, second adapter and license will be chosen at their roadmap
milestones, with short decision records. A database and web server are not POC
dependencies.
