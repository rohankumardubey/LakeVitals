# 0004: Evaluate small-file layout with explicit policies and exact coverage

Date: 2026-12-01

Status: accepted for the first diagnostic rule, `layout.small-files`, version 1.

## Context

The local reader supplies normalized active-file metadata. P2.1 requires small-file
count/byte ratios and size distributions, without coupling rule evaluation to
Delta Kernel or prescribing one optimal file size for every workload.

Incomplete inventories can change ratios in either direction. A share calculated
from an observed subset is not proof that the full table meets a policy threshold.
An empty inventory, unknown sizes and a zero total-byte denominator also have
different meanings and must produce different outcomes.

## Decision

Add a pure `checks` library with three responsibilities:

- `file_sizes`: collect measurements from complete file sizes and summarize their
  distribution, without evaluating policy outcomes or reading sources.
- `ratio`: preserve exact integer fractions and compare using u128 products.
- `small_files`: validate policy, evaluate completeness, construct evidence and
  attach qualified findings to existing assessment contracts.

No new dependencies, source I/O, wall-clock reads or source mutations are required.
The evaluator returns snapshot identity alongside its profile and check result.

## Policy semantics

Every policy explicitly supplies an ID, positive cutoff in bytes, positive minimum
small-file count, decision basis, minimum share and finding severity. There is no
default policy or universal compaction target.

A file is small if `size_bytes < cutoff_bytes`. Equality is not small. A finding
requires both `small_file_count >= minimum_small_files` and a selected share
greater than or equal to its threshold. Select one basis per policy:

- Count share: small measured files / all measured files.
- Byte share: bytes in small measured files / bytes in all measured files.

Both shares are retained when their denominators exist, regardless of the chosen
basis. Share thresholds lie in [0, 1]; denominators cannot be zero. Fractions stay
exact, including threshold equality and values near u64 limits. Threshold zero
does not flag tables with no small files because the positive minimum-count
condition still applies.

Effective policy revisions encode the cutoff, minimum count, basis, reduced
threshold fraction and severity. Equivalent fractions such as 1/2 and 2/4 produce
the same revision. Rule version and policy ID are recorded separately. This is a
deterministic content description, not a cryptographic signature or wire format.

## Measurement semantics

Profile only complete file sizes. A partial numeric size is not an exact size and
is excluded alongside unavailable sizes. Record observed, measured and unmeasured
file counts, measured bytes, small-file count/bytes and observed size coverage.
These metrics never claim coverage of uncollected inventory entries.

Percentiles use nearest rank over sorted complete sizes, including zeroes:
`ceil(p * n / 100) - 1`. Report minimum, p50, p95, p99 and maximum. An even-sized
population uses the lower middle value for p50. Empty measured populations have
no distribution. Ratios with zero denominators are absent, never invented as zero.

Byte accumulation uses checked u64 arithmetic. Duplicate file paths and overflow
return typed evaluation errors; they never produce an assessment that looks
healthy. The profiler allocates memory proportional to the inventory and sorts
measured sizes in O(n log n). Bounded large-table processing remains MVP work.

## Outcome semantics

| Input | Outcome |
| --- | --- |
| Complete, nonempty inventory with complete sizes | Passed or findings according to the policy |
| Complete empty inventory | Passed for this layout rule, with zero counts and no share/percentile evidence |
| Complete zero-byte files, count basis | Count share remains valid and policy evaluation proceeds |
| Complete nonempty inventory with zero total bytes, byte basis | Not assessed because byte share is undefined |
| Partial inventory or any incomplete sizes, with at least one complete size | Partial, with subset measurements and no full-table findings |
| No complete sizes, including an empty partial subset | Not assessed; profile counts remain available with partial coverage |
| Unavailable inventory | Not assessed, preserving the source unavailability reason |

For all-unavailable sizes, preserve a uniform unavailability reason when possible.
Mixed causes or partial sizes use not-collected with an explicit explanation.

The conservative partial-data policy deliberately suppresses findings rather
than extrapolating subset ratios. A future bounds-based rule may retain provable
findings, but requires separate semantics and tests. A pass here describes only
the small-file rule, not overall table or lakehouse health.

## Evidence and recommendations

Evidence includes measured values, units, scope and available shares/distribution.
Partial assessments tag their measurements as partial. Findings retain severity,
the exclusive size cutoff, inclusive minimum count/share thresholds and policy
context. They recommend reviewing batching and compaction suitability; they do
not promise latency improvements, savings, or execute maintenance commands.

The `check_small_files` example accepts every policy parameter explicitly. It
prints a diagnostic result and exits zero after successful evaluation, including
findings or incomplete outcomes. Invalid arguments and execution failures return
nonzero. This is a demonstration, not the future CLI scan exit-code contract.
