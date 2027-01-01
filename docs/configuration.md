# Scan configuration

The [sample config](../lakevitals.example.json) selects the synthetic local Delta
fixture and enables all three diagnostics. Its thresholds illustrate the format.
See the [scan guide](scan.md#select-checks-and-destinations) for a runnable
single-rule config, or load a config through the Rust API.

```rust
use lakevitals::config::{ConfigError, ScanConfig};

fn main() -> Result<(), ConfigError> {
    let config = ScanConfig::load("lakevitals.example.json")?;
    if let Some(policy) = config.rules().small_files() {
        println!("{}", policy.context().policy.revision);
    }
    Ok(())
}
```

## Version 1

The file is UTF-8 JSON with required `version`, `tables` and `rules` keys.
`version` must be the integer `1`. Unknown or repeated keys, unknown sources
and rules, incorrect types, missing required values and explicit `null` values
are rejected.

### Tables

Provide a nonempty array. Each entry has a unique `id`, a `source` of
`"local_delta"`, and a local directory `path`. IDs are public, case-sensitive
aliases of at most 256 ASCII characters. Start with a letter or digit and use
letters, digits, dots, underscores or hyphens. The scan uses the alias in reports
and terminal source diagnostics. Choose aliases you can share and keep them
stable across runs. See the [output disclosure policy](output-disclosure.md).

Use native absolute paths or paths relative to this configuration file.
Blank paths, control characters, and URL schemes are invalid. Dot segments
are resolved lexically before use. Duplicate resolved paths are rejected,
including relative and absolute spellings of the same normalized path.
Validation does not access the tables, so symlink aliases, existence and table
compatibility are checked by the execution layer. Environment variables and
home-directory shortcuts are treated as literal path text.

### Rules

Supply at least one of the sections below. Omitting a section disables it for
every selected table. All fields in an enabled section are required. Severity
is `info`, `warning` or `critical`. A basis is `files` or `bytes`. Ratios
use unsigned integer `numerator` and positive integer `denominator` fields,
preserving exact comparisons. Counts, bytes and milliseconds are unsigned
64-bit integers.

| Section | Required settings |
| --- | --- |
| `small_files` | Positive `cutoff_bytes` and `minimum_small_files`, a `basis`, a `minimum_share` between zero and one inclusive, and `severity`. |
| `recency` | Positive `expected_cadence_millis`, nonnegative `grace_millis`, and `severity`. The cadence plus grace must fit in an unsigned 64-bit integer. |
| `partitions` | Positive `tiny_cutoff_bytes`, `minimum_tiny_share` between zero and one inclusive, `minimum_partitions` of at least two, `imbalance_basis`, `minimum_imbalance_share` greater than zero and at most one, and `severity`. |

Equivalent ratios produce comparable effective policy identities. Changes to
decision settings change the effective revision for that rule. Table selection,
output preferences and formatting do not change rule identities. Version 1
has no per-table overrides or implicit rule defaults.

### Output preferences

The optional `output` object accepts `json` and `html` filename paths. A missing
field leaves that destination unspecified. Relative paths in `output` use the
config directory. Config validation rejects overlapping destinations and paths
that lexically overlap a selected table directory.
The loader never creates directories or writes reports. The scan command uses
`output.json` by default, `output.html` with `--format html`, or both configured
destinations with `--format both`. For one format, `--output` can set or override
its destination using a path relative to the working directory or an absolute
path. See the [scan options](scan.md#options-and-path-precedence) for directory,
overwrite, and publication behavior.

## Library entry points

`ScanConfig::load` only reads the specified file. `ScanConfig::from_json` parses
in memory and takes an absolute base directory for relative paths.
`ScanConfig::to_json` serializes validated settings with absolute paths so they
can be loaded with the same meaning from any base directory. Serialized config
contains paths. Validation errors include trusted field names or JSON
line/column positions and omit input values, raw parser messages and paths.
