# 0006: Partition layout, exact shares and incomplete coverage

Status: accepted.

## Decision

Rule `layout.partitions`, version `1`, profiles normalized identity partitions
without source I/O. A composite key is a vector of optional strings in declared
column order. SQL null is `None`, distinct from every literal string. Paths and
delimiter-concatenated strings never determine grouping. Output groups have a
deterministic key order, independent of input file or map insertion order.

A complete per-file partition map must contain exactly the declared keys.
Missing or extra keys, duplicate/empty column declarations and duplicate active
paths are typed errors. Unavailable or partial maps are excluded from grouping,
with incomplete coverage recorded. Partial column declarations cannot establish
key identity and produce a not-assessed result. Unavailable declarations or
inventories preserve their reason. Known unpartitioned tables are not assessed
because this rule does not apply to them; inventory is not interpreted in that
case. No synthetic empty partition is created.

## Measurements and policy

The profiler records observed/grouped files, grouped files with complete sizes,
measured bytes, per-partition file counts and measured bytes, and partition
counts. Per-partition measured bytes are a subtotal, not a complete partition
size when any of its observed files lack a complete size. Byte distributions
and tiny candidates use only fully sized observed groups. File-count
distributions use all observed groups. Percentiles use the shared nearest-rank
implementation, including zero values.

Policies explicitly configure all thresholds and severity:

- Positive tiny-partition byte cutoff. A fully sized group is tiny strictly below
  this cutoff; equality is not tiny. Zero-byte groups are tiny.
- Minimum tiny-partition share between zero and one, inclusive. The denominator
  is the number of fully sized observed groups. Equality triggers a finding,
  provided at least one group is tiny, even when the minimum share is zero.
- Minimum observed partition count, at least two, required for evaluation of
  this combined rule. Empty and single-partition tables remain not assessed.
  A policy may require a larger sample. Profiling remains available below it.
- An imbalance basis of file share or byte share, and a positive minimum share
  no greater than one. The numerator is the largest observed partition's file
  count or measured bytes; the denominator is all grouped files or measured
  grouped bytes. Equality triggers a finding. This measures concentration, not
  a max/min ratio. No thresholds are prescribed as workload recommendations.

Shares use exact integer ratios and overflow-safe cross multiplication. Effective
policy revisions include every setting and canonicalize equivalent fractions.
Byte totals use checked addition. Shared sample distributions also support the
existing file-size profiler without changing its public byte-unit fields.

## Outcomes and evidence

A complete, applicable profile produces a pass or up to two findings: tiny
partitions and the selected concentration signal. Each finding carries measured
values, explicit thresholds, caller-selected severity and a review action. The
enclosing assessment records rule/policy identity and evidence provenance; the
evaluation retains snapshot identity. Per-partition groups remain inspectable
in the profile, while check evidence summarizes the population with units and
explicit denominators.

Incomplete inventories, keys or sizes produce partial profiles and assessments,
with no full-table findings or passes. The collected subset is never extrapolated.
Coverage ratios are among observed entries, not among uncollected files. A
partial empty inventory stays partial, even though its observed count is zero.
Undefined ratios and absent distributions are omitted, never replaced with zero.

With complete zero-byte groups, file-share policies can evaluate tiny partitions
and file concentration. Byte-share concentration is undefined and the combined
check remains not assessed with a reason; it never falls back to another basis.
Likewise, insufficient sample size produces not assessed rather than healthy.

Layout concentration is not proof of workload skew, query latency or savings.
Recommendations ask for workload-aware review of partition granularity and
update patterns. No repartitioning, clustering, table rewrites or other source
changes are performed. Hidden/transformed partition specifications and common
multi-rule orchestration are separate work.

## Demonstration

The `check_partitions` example accepts a local table path and every policy setting.
It prints the profile and assessment. As with the existing diagnostic examples,
successful evaluation (including findings or incomplete outcomes) exits zero,
invalid arguments exit two and execution errors exit one. These do not define
the future scan command's exit-code contract.
