# 0014 Store immutable local assessment runs

Status: accepted.

Store named runs as versioned envelopes around the existing report contract.
This preserves optional schema, coverage, revisions, and exact values without
changing the standalone JSON version. Explicit run names identify baseline
and current entries. Reuse report destination protection, stage on the
destination filesystem, sync before publication, and publish history without
replacing an existing entry.

Use the report's public source ID, table alias, and format as the comparison
scope. Require exact report/model and adapter compatibility, plus matching
rule versions and effective policies for each completed check. Keep failures
local to the affected tables or checks once run scopes agree.

Version 1 findings use known rule IDs and decision threshold metrics as
semantic keys. This avoids coupling comparisons to observation prose or
array order. Compare exact decision evidence and severity only for complete
matching checks. See the [history guide](../history.md) for wire and CLI behavior.
