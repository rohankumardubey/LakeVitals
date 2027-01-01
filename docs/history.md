# Local assessment history

Save named runs when you want to compare repeat assessments. The scan writes
its selected report formats and a versioned history entry in a separate local
directory. A comparison uses two explicit run IDs.

## Save and compare two runs

From the repository root, use the included synthetic Delta fixture and a new
pair of run IDs.

```sh
mkdir -p reports/history
cargo run --locked -- scan --config lakevitals.example.json \
  --output reports/baseline.json --history-dir reports/history \
  --run-id baseline --source-id local-demo
cargo run --locked -- scan --config lakevitals.example.json \
  --output reports/current.json --history-dir reports/history \
  --run-id current --source-id local-demo
cargo run --locked -- compare --history-dir reports/history \
  --baseline baseline --current current
```

Both demo scans return exit code `1` because the fixture has findings. The
comparison returns `0` because every selected check can be compared. The file
layout findings persist. Measured commit age can increase between scans of the
same revision.

Supply `--history-dir`, `--run-id`, and `--source-id` together. A run ID starts
with a lowercase ASCII letter or digit and uses up to 64 lowercase letters,
digits, hyphens, or underscores. The source ID is a public label of up to
256 ASCII letters, digits, dots, hyphens, or underscores with at least one
letter or digit. Use the same source ID and table aliases for repeat scans of
the same logical sources and tables. Choose distinct aliases when the source
or table changes.
The history directory must exist and stay outside table and log directories.
Keep ordinary report destinations outside that directory.

## Saved runs

A history directory holds one `run-<id>.json` file per published run. The file
contains `history_version`, `run_id`, and the embedded versioned JSON report.
This keeps snapshot revisions, assessment timestamps, policies, evidence,
coverage, and any schema already included in the report. Configured scans
omit schema under the [output disclosure policy](output-disclosure.md).
Library callers can include schema explicitly through the
[JSON report API](json-report.md).

LakeVitals stages files before publication and publishes the history entry
after the selected standalone reports. Each history file is synced and
published without replacement. A run with exit code `3` is saved with its
incomplete coverage. An interrupted write can leave a temporary file, which
named loads ignore. A publication failure can leave earlier standalone reports
in place. Choose a new run ID to retry an already published run. The scan's
`--overwrite` flag applies to standalone reports.

The loader checks the history version, the requested name, the embedded report,
and agreement between recorded coverage and table/check outcomes. A missing
or corrupt run reports an error for the specified baseline or current run.
The store chooses no automatic baseline. Retain the names and files you want
to compare.

## Compatibility and change labels

Both runs must use the same report schema and assessment model versions and
select the same set of source ID, table alias, and table format tuples. Table
order can differ. The current assessment time must be at least as recent as
the baseline. Table snapshot revisions can differ.

On each table, comparison requires loaded snapshots from the same adapter
and adapter version. Each compared check needs the same rule ID and version,
the same effective policy ID and revision, and completed evidence in both runs.
A disabled rule, source failure, partial check, unassessed check, or rule error
is reported as **Not comparable** for the affected entry. Other compatible
checks can still show changes.

Finding identity comes from the built-in rule and its decision metric.
Partition concentration and tiny partitions have separate identities.
Comparisons use the selected small-file share, commit age, tiny-partition
share, or largest-partition share as applicable. Exact ratios are compared as
fractions. Equivalent fractions remain equal even when the underlying counts
change.

| Label | Meaning |
| --- | --- |
| New | The finding occurs only in the current completed check. |
| Resolved | The finding occurs only in the baseline completed check. |
| Persistent | The finding remains with equal decision evidence and severity. |
| Worsened | Decision evidence or severity increased and the other stayed equal or increased. |
| Changed | The finding persists with a decrease or mixed movement in evidence and severity. |

These are diagnostic changes under the recorded policy. Assess query
performance, workload skew, and costs using separate workload evidence.

## Comparison exit codes

| Code | Result |
| --- | --- |
| `0` | All selected entries could be compared, regardless of which changes were found. |
| `2` | Invalid arguments, a missing or invalid run, mismatched report scope or versions, or reversed time order. |
| `3` | At least one table or check could not be compared. The output retains compatible results. |
| `4` | A directory or file I/O failure prevented the comparison. |

The [scan exit codes](scan.md#exit-codes) still apply when saving history.
Use `history::HistoryStore` to prepare, stage, publish, and load entries in
Rust, and `history::compare` for the same typed comparison used by the CLI.
