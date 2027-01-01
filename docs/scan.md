# Scan tables and read reports

LakeVitals assesses Delta table metadata and writes versioned JSON, standalone
HTML, or both from the same assessment. HTML supports interactive review. JSON
contains coverage, findings, and exact metric values for programmatic use.

## Prerequisites and support

Use the stable Rust toolchain from [rustup](https://rustup.rs/) and run the
examples from the root of a LakeVitals checkout in a POSIX-compatible shell.
Cargo may need network access to fetch build dependencies the first time.
The scan itself uses the local filesystem. It needs read access to each table's
metadata and write access to the report directory.

| Area | Supported in this preview |
| --- | --- |
| Sources | Explicit local filesystem paths to Delta table roots. Catalog discovery, cloud object stores, and Databricks workspace connections are outside this preview. |
| Table format | Parquet Delta with reader version 1 and writer version 1 or 2. Column mapping, deletion vectors, and newer protocol versions are unsupported. |
| Snapshot replay | JSON transaction logs, classic single-file Parquet checkpoints, and checkpoints followed by JSON commits. |
| Diagnostics | Small files, Delta commit recency, and identity-partition layout. All three checks use table metadata. |

See the [reader compatibility decision](decisions/0003-local-delta-kernel-reader.md)
for validated fixture cases and protocol details.

## Run the sample scan

The [included configuration](../lakevitals.example.json) selects one synthetic
table and enables all three checks.

```sh
mkdir -p reports
cargo run --locked -- scan --config lakevitals.example.json --format both
```

The scan writes `reports/demo.json` and `reports/demo.html`. It loads 1 of 1
tables, completes 3 of 3 checks, and records 4 findings, so the exit code is
`1`. Open `reports/demo.html` in a browser. It works offline.

If either demo file exists, the scan exits with code `4`. Rerun with
`--overwrite` to replace the demo files, or use distinct output paths to keep
the previous reports.

## Select checks and destinations

This config enables only the small-file check. It uses paths relative to
`reports/small-files-scan.json`.

```sh
mkdir -p reports
cat > reports/small-files-scan.json <<'JSON'
{
  "version": 1,
  "tables": [
    { "id": "demo", "source": "local_delta", "path": "../tests/fixtures/delta/minimal" }
  ],
  "rules": {
    "small_files": {
      "cutoff_bytes": 1024,
      "minimum_small_files": 1,
      "basis": "files",
      "minimum_share": { "numerator": 1, "denominator": 2 },
      "severity": "warning"
    }
  },
  "output": { "json": "small-files.json" }
}
JSON
cargo run --locked -- scan --config reports/small-files-scan.json
```

The default JSON scan writes `reports/small-files.json` and exits with code `1`.
It completes 1 of 1 selected checks and records 1 finding. To write HTML
without changing the config, give the CLI a destination.

```sh
cargo run --locked -- scan --config reports/small-files-scan.json \
  --format html --output reports/small-files.html
```

The HTML scan writes `reports/small-files.html` and returns the same coverage
and exit code. See the [configuration reference](configuration.md) for all
settings and policy units.

### Options and path precedence

| Option | Behavior |
| --- | --- |
| `--config <file>` | Required for a scan. The path is relative to the working directory unless absolute. The config must be valid even when a CLI option overrides its output. |
| `--format <type>` | `json` uses `output.json`. `html` uses `output.html`. `both` requires two distinct configured destinations. Omitting the flag selects `json`. |
| `--output <file>` | For one format, supply the destination if the config omits it or override the configured destination. This flag is unavailable with `both`. |
| `--overwrite` | Allow replacement of an existing regular report file. Without it, an existing report is a publication failure. |
| `--history-dir <dir> --run-id <id> --source-id <id>` | Save an immutable named run with a public source identity. Supply all three together. See [local history](history.md). |
| `--help` | Run `lakevitals scan --help` by itself for scan options. |

Paths inside the config, including table paths, are relative to the config
directory unless absolute. A relative `--output` path uses the shell's working
directory. The selected format determines report contents regardless of the
filename extension.

Create each report's parent directory before scanning. Choose destinations
outside Delta table directories and transaction logs, with paths distinct from
the config file. LakeVitals rejects a symbolic link at the report filename.
When writing both formats, LakeVitals stages both reports before publishing
either. Publication is atomic per file where supported. A late failure
publishing the second file can leave the first in place.

## Inspect a finding

Start at **Assessment coverage**, then find the **Small files** result in
**Prioritized findings**. Follow **View rule evidence for this finding** and
expand **Policy and evidence for Small files**. The rule shows 1 of 2 active
files smaller than 1,024 bytes. The exact count share of 1/2 meets the
configured threshold. The check details include the rule and policy
revisions, measured evidence, thresholds, recommendation, and limitations.
Use separate workload measurements to establish query latency or cost savings.

Use **Skip to report** to go straight to the report body with a keyboard.
The section links and evidence links are reachable with Tab. Open a focused
evidence disclosure with Enter or Space. In JSON, the three zero-based positions
in each `summary.prioritized_findings` entry identify the table, check, and
finding. The table carries the snapshot revision, and the check carries its
context, evidence, and finding details. See the [JSON contract](json-report.md)
and [HTML report guide](html-report.md).

## Inspect incomplete coverage

Run the POC acceptance demo to keep healthy, findings-only, and mixed scan
reports in a temporary directory.

```sh
LAKEVITALS_KEEP_POC=1 cargo test --locked --test poc_acceptance -- --nocapture
```

The harness exits successfully when its assertions pass. In its printed directory,
open `mixed/report.html` or read `mixed/report.json`. The mixed scan itself
returns `3`. It loads 6 of 8 tables, completes 16 of 24 selected checks, and
retains 3 findings. Two checks are **Not assessed**, including the recency check
without a usable timestamp. Two failed sources account for six skipped checks.
See the [POC validation guide](poc-validation.md) for the other runs and the
independently specified results.

A completed check either passed or produced findings. A **Partial** check has
some evidence and an explicit coverage limit. A **Not assessed** check lacks
the evidence or required conditions for a conclusion. **Error** records a rule
failure. When a source fails to load, its selected checks are skipped and the
other tables retain their results. Read coverage alongside the findings list
before drawing a health conclusion.

## Exit codes

| Code | Scan result |
| --- | --- |
| `0` | All selected reports were written. All selected checks completed with zero findings. |
| `1` | All selected reports were written. All selected checks completed with one or more findings. |
| `2` | Input was invalid, such as unsupported arguments, an invalid or unreadable config, a missing destination setting, or an unsafe report path. |
| `3` | All selected reports were written with incomplete coverage. This includes failed tables, partial or unassessed checks, and rule errors. |
| `4` | A fatal execution or publication failure prevented the scan from completing, such as a missing report directory or an existing report without `--overwrite`. Inspect the terminal error and verify which report files were published. |

An incomplete scan returns `3` even if it has findings. Exit codes `0`, `1`,
and `3` indicate the selected reports and any requested history entry were
written. A zero-finding result
applies to the configured checks and thresholds. Terminal diagnostics use the
configured aliases and sanitized source messages. See the
[output disclosure policy](output-disclosure.md).
