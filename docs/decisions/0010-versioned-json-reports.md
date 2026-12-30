# 0010: Versioned JSON reports

Status: accepted.

The public report DTOs have a schema version independent of the internal model
and package version. Encoding maps the shared summary and original diagnostic
run once. Ranked findings refer to the original table/check/finding positions,
so evidence and policy context stay in one place. The reader validates the
wire shape, outcome evidence and references without rerunning diagnostics.

Use canonical decimal strings for measurements, time values and totals. JSON
numbers preserve small structural values such as schema versions and indexes.
This keeps exact ratios and full 64-bit values portable to consumers using
double precision numbers.

Export public source aliases plus redacted table and revision identities.
Keep typed coverage, errors and bounded profiles. Raw paths, partition keys,
adapter messages and free-form provenance stay outside the report. Schema
projection is explicit and requires the same normalized snapshot identity.
See the [JSON report reference](../json-report.md) for wire and compatibility
rules and the checked synthetic fixture.
