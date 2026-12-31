# Standalone HTML assessment report

Produce HTML alongside JSON using the same assessment time and table snapshots.

```sh
mkdir -p reports
cargo run --locked -- scan --config lakevitals.example.json --format both
```

Open `reports/demo.html` in a browser. The file includes its styles and uses
native links and disclosure controls for navigation. It works offline and
requires no scripts, fonts, or services from outside the file. The sample
exits with code 1 and writes both reports because it has findings.
Use `--format html` to write the HTML report alone. See the [scan guide](scan.md).

## Reading the report

Coverage shows the same requested tables, selected checks, outcome counts, and
finding order as the [JSON report](json-report.md). The finding list links to
the corresponding check within its table. Expand **Policy and evidence** to
inspect the rule and policy versions, measured values and units, evidence
coverage and provenance, and any thresholds, recommendations, and limitations.
The table results include source failures and the checks skipped as a result.
Partial and unassessed outcomes remain visible beside completed checks.

An empty report, an all-failed scan, or a table with no enabled checks has
an explicit coverage message. An empty findings list only describes the
recorded findings.

## Rendering from Rust

Use `JsonReport::to_html()` on the same report value used to encode JSON.
The renderer accepts the versioned report data and produces text. It uses
the shared projection, including the bounded inventory data and redaction
rules. Report values appear as escaped text. All links point to section or
check IDs built from report positions. HTML enforces a restrictive content
security policy in addition to the escaping boundary.
See the [output disclosure policy](output-disclosure.md) for public identifiers,
withheld fields, and imported report behavior.
