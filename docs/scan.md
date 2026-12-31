# Configured scan

Run a configured assessment over explicitly listed local Delta tables and write
versioned JSON, standalone HTML, or both.

```sh
mkdir -p reports
cargo run --locked -- scan --config lakevitals.example.json --format both
```

The sample uses a synthetic Delta log and writes `reports/demo.json` and
`reports/demo.html`. The command exits with code 1 because all checks complete
and produce findings. Both reports include the table revision, evidence,
coverage and prioritized findings.
See the [configuration reference](configuration.md), [JSON report contract](json-report.md),
and [HTML report guide](html-report.md).

## Options

| Option | Behavior |
| --- | --- |
| `--config <file>` | Required. Load validated table paths and diagnostic policies from version 1 JSON. Relative paths in that file use its directory. |
| `--format <type>` | Write `json` (the default), `html`, or `both`. |
| `--output <file>` | Override the selected format's path relative to the working directory. For `both`, supply distinct `output.json` and `output.html` paths in the config. |
| `--overwrite` | Allow replacing existing regular files at the report destinations. The default refuses to overwrite an existing report. |
| `--help` | Print scan usage. |

Select table paths in the config. The command processes them in that order
with one snapshot load per table and one scan-start timestamp for collection
and evaluation. Both formats use the `local-delta` source alias and the
configured table ID for every request. Failed requests preserve the selected
checks that were skipped. Both formats use the same check and finding outcomes.

Each report's parent directory must exist. The command validates source and
destination paths, including symbolic links, then stages and syncs each report
in its destination directory. Publication uses a same-directory rename or
the platform's no-clobber operation. Source table directories, transaction
logs, and the input config are protected from publication. These checks cover
existing paths and detect changes between validation steps. Directory aliases
and permissions should stay stable while a scan runs. When both formats are
selected, both are staged first. Publication is atomic per file where supported.
A late failure publishing the second file can leave the first in place.

## Exit codes

| Code | Result |
| --- | --- |
| `0` | The report was written, all selected checks completed, and there were no findings. |
| `1` | The report was written and all selected checks completed, with one or more findings. |
| `2` | Invalid arguments, invalid or unreadable config, missing output selection, or an unsafe destination. |
| `3` | The report was written with incomplete coverage. This includes failed tables, partial or unassessed checks, and rule errors. |
| `4` | The scan could not publish all selected reports or hit a fatal execution error. An existing file without `--overwrite` also returns this code. |

Incomplete coverage takes precedence over findings. If a source fails, the
report still includes its error and the results from any successfully loaded
tables. The terminal prints coverage counts and typed source error messages
with the same configured aliases. Read either report for findings and evidence.
See the [output disclosure policy](output-disclosure.md).
