# 0009: Shared assessment coverage and finding order

Status: accepted.

## Summary boundary

`AssessmentSummary::from_run(&run)` builds one view for future CLI, JSON and
HTML consumers from a diagnostic run or a scan of bare check assessments.
Consumers read its counts and ranked findings directly. The summary uses the
recorded outcomes and evidence without accessing sources, clocks or templates.
It borrows the run and leaves the original table and check order intact.

## Coverage denominators

| Count | Definition |
| --- | --- |
| Requested tables | Every table entry in the run, including failed requests and repeated identities. |
| Loaded tables | Entries with a normalized snapshot. Includes tables without selected checks. |
| Failed tables | Entries that failed to load a source snapshot. Loaded plus failed equals requested. |
| Loaded tables without selected checks | Loaded entries whose check list is empty. |
| Tables with completed checks | Loaded entries with at least one check that passed or produced findings from complete evidence. |
| Selected checks | One entry per recorded table/check result, plus each configured check skipped because its source failed to load. Disabled rules are omitted. |
| Completed checks | Passed checks plus checks with a complete findings outcome. A check with multiple findings counts once. |
| Partial, not assessed and error checks | Separate outcomes on loaded tables. Partial findings stay ranked while their check stays partial. Not assessed includes unavailable evidence and inapplicable rules, with the original reason retained. |
| Skipped after source failure | Selected policy contexts on failed table entries. These checks never obtained a snapshot. |

Table coverage uses requested tables as the denominator. Check coverage uses
selected checks, including skips after source failure. The number of selected
checks on loaded tables excludes those skips. Completed, partial, not assessed,
error and skipped counts add up to selected. A zero denominator and a loaded
table with zero checks provide no basis for a health conclusion. The summary
exposes counts and findings and leaves aggregate health out of the contract.

## Finding priority

Rank findings by severity from critical to warning to info, then by table ID,
adapter name and rule ID in ascending string order. Use the original zero-based
table, check and finding positions as the final tie-breaker. This preserves
individual occurrences even when repeated requests have identical keys. The
ordering uses no table location or source path.

Ranked entries borrow the original findings, snapshot and assessments. The
assessment holds the effective policy, evidence, coverage and reason for the
finding. The run remains available to inspect skipped checks, source failures,
checks without findings and rule-specific profiles.
