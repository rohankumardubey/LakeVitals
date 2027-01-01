# JSON assessment report

The report module projects an existing diagnostic run and its shared summary
into a versioned JSON document. Both export and reading operate in memory.
`JsonReport::to_json` returns the document as UTF-8 text with a trailing line feed.
A caller chooses where to put it. The [scan command](scan.md) publishes this
document to the configured destination.

```rust
use lakevitals::{
    diagnostics::DiagnosticRun,
    report::{JsonReport, ReportError, ReportTarget},
    summary::AssessmentSummary,
};

fn encode(run: &DiagnosticRun, targets: &[ReportTarget<'_>]) -> Result<String, ReportError> {
    let summary = AssessmentSummary::from_run(run);
    JsonReport::from_summary(&summary, targets)?.to_json()
}
```

Supply one target per requested table in the run's order. A target's source ID
is a public alias for that source instance, such as `local-fixtures`. Use the
same alias across runs and distinct aliases for different sources. Table IDs
are scoped by source and format. The alias travels independently of the
adapter name/version and never comes from a path, connection string or credential.

## Version 1

| Field | Contract |
| --- | --- |
| `schema_version` | Numeric version of the JSON layout, currently `1`. |
| `model_version`, `tool_version` | The producer's internal model version and package version. |
| `assessed_at_utc_ms` | Signed decimal string of milliseconds since the Unix epoch. |
| `summary.tables`, `summary.checks` | Counts and denominators from the [shared summary](decisions/0009-assessment-summary.md). |
| `summary.prioritized_findings` | Ordered, zero-based table/check/finding array indexes. Use the reference to look up evidence, policy context and revision on the original entries. |
| `tables` | Entries in request order. Loaded tables keep snapshot and ordered checks. Source failures keep an error code and selected but skipped policy contexts. |

Loaded checks carry rule ID/version, effective policy ID/revision, a tagged
outcome, ordered evidence and findings, and optional rule details. Failed
checks have an error code and any defined typed arguments. Unassessed checks
retain their unavailable code and partial checks keep a reason. The
`complete`, `partial` and `unavailable` metadata tags distinguish a measured
value, a measured subset and missing evidence. Unavailable metadata omits the
value. An absent optional section was not projected. A JSON null in a
nullable field has the meaning of that field, such as an undefined
distribution or an identifier withheld by the export policy.

Measurement integers, report counts, UTC times, durations and both parts of
exact ratios are canonical decimal strings. They preserve the full signed or
unsigned 64-bit range in browsers and other JSON consumers. The version fields,
array indexes and decimal schema precision/scale are JSON numbers. Evidence
units are explicit, including bytes, count, ratio, UTC milliseconds and
duration milliseconds.

The file and partition profiles export aggregate counts, byte totals and
distributions. Their size is independent of the number of files or partition
keys. Optional normalized schema is requested with
`ReportTarget::with_schema_from(&snapshot)` on a loaded result. The supplied
snapshot must match the result identity and revision. Schema fields retain
available logical types, nullability and nested structure.

## Export and privacy

Configured scans use the public table alias from config for loaded and failed
tables. When saving [local history](history.md), the public `--source-id` alias
also appears in the report. Library callers can supply a table alias with
`ReportTarget::with_table_alias`.
The shared projection retains typed evidence and error categories and withholds
raw connection details, source messages and inventory text. Review column names
before opting into schema export. Unsafe schema names and type payloads are
withheld. See the [output disclosure policy](output-disclosure.md).

The built-in rules supply diagnostic prose. The JSON writer encodes display
controls as escapes while preserving the original values on read. Reading an
external report validates the wire format and retains its content.

## Compatibility

The version 1 reader rejects unsupported versions, malformed field shapes,
invalid exact integers, inconsistent check evidence and invalid finding
references. Key order and whitespace may vary on input. Export uses fixed
field order and retains the run and summary array ordering. The JSON schema
version is independent of changes to the producer's internal model or package
version. Changes to required fields, types, enum tags, meanings, or other shapes
which strict version 1 readers would reject require a new report schema version.

The [synthetic version 1 fixture](../tests/fixtures/reports/v1.json) shows a loaded
table with unavailable commit evidence and a failed table with a skipped rule.
The [contract tests](../tests/report/contract.rs) check it against an independently
constructed run and cover mixed outcomes, exact numbers and nested schemas.
