# 0003: Use Delta Kernel for a bounded local metadata adapter

Date: 2026-12-01

Status: accepted for the initial local Delta adapter.

## Context

P1.3 requires a maintained Rust reader that reconstructs active table state from
commits and checkpoints. Custom JSON replay would duplicate protocol logic and
miss cases such as removals or retained checkpoints. LakeVitals needs metadata
without reading table data or acquiring write capabilities in its own interface.

## Evaluation

Evaluated the published crate metadata and source of Delta Kernel 0.30.1, its
default engine 0.30.1, and delta-rs (`deltalake` 1.1.2 / core 1.1.5).

| Candidate | Relevant behavior | Decision |
| --- | --- | --- |
| Delta Kernel | Snapshot construction and metadata-only scan with checkpoint/add/remove reconciliation; pluggable engines | Selected |
| delta-rs | Higher-level table, operations and storage integration APIs, built on Kernel | Useful for broader table operations; not required for this read-only adapter |
| Custom log parser | Would require implementing protocol compatibility, checkpoint decoding and replay | Rejected |

Kernel's default engine needs Arrow/Parquet and brings substantial transitive
dependencies, including cloud/HTTP dependencies. Disabling engine default features
does not make the entire dependency tree local-only. The adapter explicitly
constructs a local filesystem store and accepts filesystem paths only; no cloud
or catalog interface is exposed.

## Decision

- Pin Kernel and its default engine to exactly 0.30.1. Enable the Arrow 60 engine
  backend and disable the engine's default TLS features. Commit Cargo.lock.
- Enable Kernel's `internal-api` explicitly for table metadata/protocol access.
  The engine also uses that feature. Isolate this dependency inside `sources/delta`
  and reevaluate the mapping on every Kernel upgrade.
- Reuse a blocking `LocalDeltaReader` instance and its background executor. The
  caller supplies collection time; async callers use a blocking worker.
- Load one Kernel snapshot and consume its metadata scan with no predicate.
  Do not execute a data scan, check data-file existence, or call any write API.
- Keep schema conversion, selected-file extraction, commit timestamps and error
  translation in separate modules. Domain contracts remain free of Kernel types.

## Initial compatibility boundary

Support local Parquet Delta tables with `minReaderVersion = 1` and
`minWriterVersion = 1` or `2`. Reject newer protocol versions, column mapping,
deletion vectors and non-Parquet formats. Kernel may support more; this adapter
does not claim those features until they have independent compatibility fixtures.

Validated scenarios include JSON replay, removed/readded files, empty tables,
nested schemas, classic single-file Parquet checkpoints with deleted earlier JSON,
checkpoint-plus-commit tails, nullable partition values, missing file statistics,
unavailable commit timestamps, invalid metadata and unsupported protocol features.
Fixtures contain synthetic log entries and intentionally absent data files.
They validate metadata inventory, not data-file integrity or row readability.

Read file metadata from Kernel's selected Arrow scan rows. The convenience
`ScanFile.partition_values` materializes `HashMap<String, String>` and drops null
entries. Direct nullable-map extraction preserves SQL nulls and detects missing
keys. Respect every selection-mask entry; an omitted tail means selected. Resolve
schema fields by name rather than relying on numeric column positions.

Read commitInfo only from the JSON for the selected revision. Prefer an explicit
`inCommitTimestamp`, otherwise `timestamp`. If that JSON or timestamp is absent,
record unavailable metadata. Never substitute file mtime or an older commit's
timestamp. This is supplementary metadata extraction, not custom state replay.

Errors use typed categories and sanitized static messages. Failed replay returns
an error rather than a partial inventory labeled complete. Row counts remain
physical statistics; absent or unusable `numRecords` is unavailable rather than 0.

## Consequences

The library can produce a normalized local metadata snapshot; health rules,
the main CLI scan command and reports remain separate roadmap work. Memory is
proportional to the active inventory; bounded large-table processing is deferred
to the MVP. V2/multipart checkpoints, modern table features, cloud paths and
catalog-managed tables are outside the validated support boundary.

The Kernel feature and raw scan-row shape create an upgrade obligation. Exact
version pins and adapter integration tests make that obligation explicit.

## Sources

- [Metadata scan documentation](https://docs.delta.io/kernel/rust/reading/scan_metadata)
- [Kernel 0.30.1 snapshot API](https://docs.rs/delta_kernel/0.30.1/delta_kernel/snapshot/struct.Snapshot.html)
- [Kernel 0.30.1 scan row source](https://docs.rs/delta_kernel/0.30.1/src/delta_kernel/scan/state.rs.html)
- [Default engine 0.30.1 features](https://docs.rs/crate/delta_kernel_default_engine/0.30.1/features)
- [delta-rs core 1.1.5](https://docs.rs/deltalake-core/1.1.5/deltalake_core/)
- [Delta transaction protocol](https://github.com/delta-io/delta/blob/master/PROTOCOL.md)
