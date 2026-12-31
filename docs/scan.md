# Configured scan

Run a configured assessment over explicitly listed local Delta tables and write
one versioned JSON report.

```sh
mkdir -p reports
cargo run --locked -- scan --config lakevitals.example.json
```

The sample uses a synthetic Delta log. It writes `reports/demo.json` and exits
with code 1 because all checks complete and produce findings. The report
includes the table revision, evidence, coverage and prioritized findings.
See the [configuration reference](configuration.md) and [JSON report contract](json-report.md).

## Options

| Option | Behavior |
| --- | --- |
| `--config <file>` | Required. Load validated table paths and diagnostic policies from version 1 JSON. Relative paths in that file use its directory. |
| `--output <file>` | Override the config's `output.json`. Relative paths supplied here use the current working directory. Supply either the override or a config destination. |
| `--overwrite` | Allow replacing an existing regular file at the JSON destination. The default refuses to overwrite an existing report. |
| `--help` | Print scan usage. |

Select table paths in the config. The command processes them in that order
with one snapshot load per table and one scan-start timestamp for collection
and evaluation. JSON uses the `local-delta` source alias for this local
environment. Failed requests use their config table IDs and preserve the
selected checks that were skipped. The scanner uses the JSON output preference.
The config's HTML preference is reserved for the HTML renderer.

The report's parent directory must exist. The command validates source and
destination paths, including symbolic links, then stages and syncs the JSON
in the destination directory. Publication uses a same-directory rename or
the platform's no-clobber operation. Source table directories, transaction
logs, and the input config are protected from publication. These checks cover
existing paths and detect changes between validation steps. Directory aliases
and permissions should stay stable while a scan runs.

## Exit codes

| Code | Result |
| --- | --- |
| `0` | The report was written, all selected checks completed, and there were no findings. |
| `1` | The report was written and all selected checks completed, with one or more findings. |
| `2` | Invalid arguments, invalid or unreadable config, missing output selection, or an unsafe destination. |
| `3` | The report was written with incomplete coverage. This includes failed tables, partial or unassessed checks, and rule errors. |
| `4` | The scan could not publish a report or hit a fatal execution error. An existing file without `--overwrite` also returns this code. |

Incomplete coverage takes precedence over findings. If a source fails, the
report still includes its error and the results from any successfully loaded
tables. The terminal prints coverage counts and sanitized error messages.
Read the JSON for findings and evidence.
