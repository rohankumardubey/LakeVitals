# Output disclosure

LakeVitals selects public fields from the assessment before rendering it. The
terminal, JSON and HTML use the same projected identities, coverage, and typed
source failures. Redaction leaves check outcomes, measurements, thresholds,
finding order and exit status intact.

| Field | Default disclosure |
| --- | --- |
| Source and table identity | Configured scans use the public `tables[].id` alias for loaded and failed tables. The source ID defaults to `local-delta`. Scans saved to [history](history.md) use the explicit `--source-id` alias. The terminal includes the table alias in failure messages. Choose stable aliases independently of credentials and locations. |
| Snapshot and policy | Reports retain safe snapshot revisions, adapter labels, rule IDs and versions, and recognized typed policy settings. Source or policy text outside the public field formats is withheld. |
| Evidence and provenance | Reports keep exact numeric values, coverage, thresholds and bounded aggregates. Recognized provenance and incomplete-evidence reasons are exported as codes. Raw provenance, metric text, comments, partition keys and values, and individual file paths are withheld. |
| Source and configuration errors | Source errors retain a typed category and public message. Config diagnostics identify trusted field names, entry indexes, and parser line and column. Credentials, connection URLs, file locations, parser payloads, and upstream debug strings and backtraces are omitted. |
| Normalized schema | Library callers can explicitly include it in JSON with `ReportTarget::with_schema_from`. Review the column names before sharing. CLI reports omit schema. |

When building a report in Rust, pass a public source ID to `ReportTarget::new`.
Use `with_table_alias` to replace an adapter-provided table ID with a public
alias. Otherwise a well-formed adapter ID is retained under the adapter's public
identity contract. Public label checks validate syntax. Callers must classify
opaque IDs and never supply a secret as a public label.

## Display and import

HTML renders dynamic strings as escaped text. All links point to generated
fragment IDs. The report uses embedded styles and blocks scripts and external
resources with its content security policy. Control characters that could affect
terminal output or reorder displayed text appear as visible escapes. JSON
encodes these characters with escapes and preserves their decoded values.

`JsonReport::from_json` validates the wire format and preserves imported field
values. Treat imported reports as untrusted documents and review their content
before sharing. HTML escaping keeps imported text inert in the browser. The
diagnostic examples show revision and measurement summaries with the same
source error messages, while keeping raw metadata out of the terminal.
