# Diagnostic examples

Run these examples from the root of the repository. They use the included
synthetic Delta log and print to the terminal. Use the [scan guide](scan.md)
when you want JSON or HTML reports and the scan command's exit codes.

## Metadata inventory

```sh
cargo run --locked --example inspect_local -- tests/fixtures/delta/minimal
```

The fixture reports Delta version 1, two schema fields, and two active files.
The reader inspects the log without opening data files. See the
[reader decision](decisions/0003-local-delta-kernel-reader.md) for the
compatibility boundary.

## Small files

```sh
cargo run --locked --example check_small_files -- tests/fixtures/delta/minimal 1024 1 count 1 2
```

The arguments specify a 1,024-byte cutoff, at least one small file, and a
minimum file-count share of 1/2. The example reports 1 of 2 active files below
the cutoff and shows exact shares and size percentiles. Use `bytes` in place
of `count` to assess byte share. Incomplete evidence cannot establish a full
pass or finding. See the [small-file decision](decisions/0004-small-file-diagnostics.md).

## Commit recency

```sh
cargo run --locked --example check_recency -- tests/fixtures/delta/minimal 1000 200 5000
```

The fixture's latest commit is at epoch millisecond 200. At assessment time
5,000, its age of 4,800 ms exceeds the 1,200 ms cadence plus grace. Supply
`none` with zero grace for a table without an update expectation. The check
then reports that recency was not assessed. Commit recency measures the
latest Delta commit, including maintenance commits. See the
[recency decision](decisions/0005-update-recency-diagnostics.md).

## Partition layout

```sh
cargo run --locked --example check_partitions -- \
  tests/fixtures/delta/minimal 1024 1 2 2 bytes 3 4
```

This example uses a 1,024-byte tiny cutoff, a minimum tiny-partition share of
1/2, at least two partitions, and a largest-partition byte share of at least
3/4. The example reports two observed partitions and findings for tiny groups
and concentrated bytes. Use `files` to assess file concentration instead.
Layout signals call for review of the workload. See the
[partition decision](decisions/0006-partition-layout-diagnostics.md).
