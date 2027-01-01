# Architecture direction

Status: the CLI entry point, `src/model/` contracts, local Delta metadata adapter,
small-file, update-recency and partition-layout rules are implemented, with
integration tests and runnable inspection/diagnostic examples. The library
loads and validates versioned JSON configuration and runs selected rules over
supplied snapshots. A shared view summarizes coverage and ranks findings.
The report module reads and writes versioned JSON in memory and renders the
same report data as standalone HTML. The scan command loads configured local
tables and publishes the selected formats.

The [code quality and architecture standards](../AGENTS.md#code-quality-and-architecture--user-preference)
apply to every increment. Keep domain boundaries explicit, reuse shared behavior,
and split components by responsibility as the project grows. Prefer focused,
testable extension points over speculative frameworks.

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
    ▼
Shared summary + original assessment
    ├── CLI
    ├── JSON renderer
    └── HTML renderer
```

## Boundaries

| Component | Owns | Does not own |
| --- | --- | --- |
| CLI | Arguments, scan time, source orchestration, safe report publication and exit codes | Source protocol parsing or rule logic |
| Config | Versioned file parsing, validation, explicit inputs and output preferences | Source access, rule execution or report writing |
| Source adapter | Compatible snapshot loading and source-specific capability detection | Rule thresholds or report presentation |
| Model | Normalized evidence, identities, units, versions and missing-data states | Cloud SDK objects |
| Checks | Pure evaluation of evidence against policies | Network access, mutation or HTML |
| Diagnostic runner | Stable rule execution, typed details, isolated failures and skipped selected checks | Source loading, clocks or rendering |
| Summary | Coverage denominators and deterministic finding priority | Rule evaluation or presentation |
| Report | Rendering the assessment and shared summary into JSON and HTML | Recomputing coverage or findings |

The library exposes `model`, `sources::delta`, `checks`, `diagnostics`, `summary`,
`report` and `config`. The config module reuses the diagnostic policy constructors for
validation and retains explicit source kinds for future adapters. See the
[version 1 configuration reference](configuration.md).

## Contract requirements for Phase 1

The current types implement the following internal contract meanings:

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
- Assessment envelope: internal model version, tool version, policy identity,
  evaluation time and individual table/check results. The shared summary derives
  coverage counts from this envelope. The serialized report has its own wire
  schema version.

The JSON contract is validated on synthetic fixtures. Compatibility rules and
wire versioning are documented in the [JSON report reference](json-report.md)
and the [report decision](decisions/0010-versioned-json-reports.md).

## Implemented model

- `Metadata<T>` carries a complete value, a partial value with a reason, or an
  unavailable reason: not collected, missing, unsupported or inaccessible.
  `complete_value()` never returns partial data; `collected_value()` explicitly
  exposes the collected subset. Complete collections can be empty.
- `NormalizedSnapshot` records the internal model version, source/table/revision and
  adapter identity, caller-supplied collection time and `TableMetadata`.
  Nested schemas retain nullability. File metadata uses bytes and distinguishes
  physical record statistics from live logical row counts.
- Partition values distinguish a known SQL null from an absent key. The current
  partition-column model covers identity partitions for the local Delta POC;
  transformed partition specifications are deferred to a compatible extension.
- `CheckAssessment` constructors validate declared evidence. `completed()` requires
  nonempty, entirely complete evidence and derives passed/findings from the finding
  list. `partial()` requires a reason and collected evidence, and can retain
  findings. Not-assessed and error outcomes never carry a fabricated pass.
- `Finding` carries severity, observation, thresholds, likely impact, action and
  limitations. Rule/version/policy and evidence come from its enclosing check;
  table/revision identity comes from its enclosing `TableAssessment`.
- `ScanAssessment` records tool/model versions and caller-supplied assessment
  time separately from metadata collection time. Source failures retain their
  skipped policy contexts. Rule failures use a separate typed diagnostic error.
  Empty scans and tables with no checks do not imply healthy results.

The model validates structural evidence completeness, not rule correctness or
source consistency. Adapters must actually load a consistent snapshot; rules
must declare their full evidence requirements and interpret units correctly.
There are no source reads, rule evaluations, serialization, or automatic clocks
in the model. See [the contract decision](decisions/0002-internal-assessment-contracts.md).

## Delta reader boundary

`LocalDeltaReader` owns a reusable Delta Kernel engine backed by local storage.
It loads a consistent snapshot, consumes all selected metadata rows without a
predicate, and normalizes schema, partition values, file statistics and identity.
The API is blocking and accepts caller-supplied collection time.

Supported tables use Parquet, reader protocol 1 and writer protocol 1 or 2.
Kernel handles checkpoint/removal replay. Newer protocol features, column mapping
and deletion vectors are rejected rather than silently interpreted. Schema/file
mapping, commit timestamps and errors have separate modules inside the adapter.
The model itself has no Kernel types or source I/O.

File extraction honors selection vectors and nullable partition-map entries.
Missing partition keys are invalid metadata, not SQL nulls. Commit timestamps
come only from commitInfo for the selected revision. If its JSON was removed
after checkpointing, the timestamp is unavailable; file mtimes are never used.
No data-file reads, existence checks, source writes or health evaluation occur.
See [the reader decision](decisions/0003-local-delta-kernel-reader.md) for evaluation,
dependency pins, compatibility fixtures and current limits.

The POC reads local tables. A future adapter may need catalog or platform APIs
for managed tables without direct storage access. Generic format support alone
does not imply support for every platform's authentication or table features.

The long-term product scope includes discovery/listing and assessment across
lakehouse platforms, explicitly including Databricks and self-managed systems.
See [product reach](ROADMAP.txt) for the canonical scope. Adapters own authorized
catalog/schema/table discovery, authentication and source-specific metadata
access. Shared rules consume normalized capabilities without assuming a local
filesystem, a particular catalog or the Delta format. Each integration requires
its own verified support boundary before being described as supported.

## Assessment interpretation

The first rule, `checks::small_files`, profiles complete active-file sizes and
evaluates an explicit policy using count share or byte share. The reusable
`checks::file_sizes` profiler supplies counts, bytes and nearest-rank percentiles;
`checks::ratio` compares exact fractions without floating-point rounding.
Policy validation, evidence construction and outcome evaluation are separate
modules. Effective policy revisions record all decision settings.

Partial profiles retain measured-subset evidence but cannot produce full-table
findings or passes. Known-empty inventories pass this specific layout check.
Zero total bytes leave byte share undefined. Overflow and duplicate paths return
typed evaluation errors. No source SDK, file I/O or clock access is used by rules.
See [small-file semantics](decisions/0004-small-file-diagnostics.md) for precise
threshold, coverage, percentile and error behavior.

`checks::recency` evaluates a complete commit timestamp against an explicit
expected cadence plus grace and caller-supplied assessment time. Equality passes;
future complete timestamps return a typed error regardless of overdue grace.
Partial timestamps retain their provenance without a definitive age or finding.
Unavailable timestamps and unconfigured cadence remain not assessed. File
inventory and metadata collection time do not determine this check's result.
See [recency semantics](decisions/0005-update-recency-diagnostics.md) for precise
timing, arithmetic and evidence boundaries.

`checks::partitions` groups complete identity-partition keys in declared column
order, retaining SQL null as distinct from literal strings. It records per-group
file/byte totals, shared nearest-rank distributions, tiny-partition candidates
and exact largest-partition shares. An explicit policy selects file or byte
concentration and requires at least two partitions. Unknown keys, sizes and
partial inventories cannot produce full-table findings or passes. Empty,
unpartitioned and insufficient populations have explicit not-assessed outcomes.
See [partition semantics](decisions/0006-partition-layout-diagnostics.md) for
group identity, malformed metadata, zero-byte and threshold behavior.

Small files and partition imbalance are layout signals, not measured query
latency. Thresholds depend on workload and should be configurable. Update-recency
findings require an explicit cadence; an old table can be intentionally static.
Incomplete statistics must not yield exact row or null-count claims.

The shared report projection selects public identifiers, preserves typed measures
and source error categories, and withholds raw locations and diagnostic payloads.
The terminal uses that projection for source summaries. HTML renders report
strings as escaped text with generated fragment links. See the
[output disclosure policy](output-disclosure.md).

## Common diagnostic execution

`DiagnosticRunner` accepts selected policies and an explicit assessment time.
It keeps caller table order and evaluates small-file, recency and partition
policies in that order over each supplied snapshot. Each result carries the
original assessment and typed rule details. Rule errors stay local to their
check. Source failures preserve the selected policies that were skipped.
See the [runner decision](decisions/0008-common-diagnostic-runner.md).

`AssessmentSummary::from_run` derives table and check coverage and ranks
findings from the same run for all consumers. Selected checks blocked by
source failure count as skips, and original results remain inspectable.
See the [summary decision](decisions/0009-assessment-summary.md) for coverage
denominators and ordering.

The [diagnostic regression matrix](diagnostic-regressions.md) maps the coverage
and boundary contracts to tests over independently specified synthetic snapshots.

## Configured scan CLI

The scan command loads validated config, captures one timestamp, and calls the
local reader once per configured table. The runner receives each fixed snapshot
or source failure, and the report writer uses the shared summary. The CLI owns
destination validation and report publication. See the [scan decision](decisions/0011-configured-scan.md)
and [command reference](scan.md). HTML's [rendering decision](decisions/0012-standalone-html-report.md)
records how it shares report data and keeps the file self-contained.

## Local assessment history

The history store writes an immutable, versioned envelope around the report.
It shares destination validation and publication with standalone reports.
The comparison library reads the embedded report without reopening sources
and compares completed checks under compatible scopes and policies. The CLI
publishes and reads named entries and presents typed results.
See the [history guide](history.md) and
[storage and compatibility decision](decisions/0014-local-assessment-history.md).

## Future decisions

The second adapter and license will be chosen at their
[development-plan](ROADMAP.txt) milestones, with short decision records. A database
and web server are not POC dependencies.
