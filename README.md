<p align="center">
  <img src="docs/assets/lakevitals-hero.png" alt="LakeVitals. Lakehouse health, backed by evidence. Observe. Understand. Improve." width="100%">
</p>

<p align="center">
  <a href="#getting-started">Start</a>&#8239;·&#8239;<a href="docs/architecture.md">Architecture</a>&#8239;·&#8239;<a href="CONTRIBUTING.md">Contribute</a>&#8239;·&#8239;<a href="https://github.com/rohankumardubey/LakeVitals/actions/workflows/ci.yml">CI</a>
</p>

## Overview

LakeVitals is a Rust toolkit for assessing lakehouse table health. It is being built
to turn table metadata into clear diagnostics and practical recommendations,
with enough evidence to explain every finding.

The goal is simple: help data engineers decide which tables need attention,
understand why, and choose a sensible next action.

**Development preview.** The library reads metadata from baseline local Delta
tables and evaluates small-file, update-recency and partition-layout policies.
The CLI scans configured local tables and writes
[versioned JSON](docs/json-report.md) and [standalone HTML](docs/html-report.md)
reports with coverage counts, prioritized findings, and supporting evidence.
Runnable examples demonstrate the individual diagnostics.
There is no supported release or published package today.

## Design principles

**Evidence before conclusions.** Findings carry measured values, policy context
and limitations. Missing metadata stays distinct from a healthy result.

**Read-only assessment.** The scanner inspects table metadata and
recommend actions. Compaction, cleanup and other table mutations stay outside
the assessment workflow.

**A portable core.** Source adapters, domain contracts, diagnostic rules and
renderers have separate responsibilities. The first adapter reads local Delta Lake
metadata; additional environments will follow validated source support.

**Useful, qualified recommendations.** File layout can suggest performance risks.
Commit recency can reveal an overdue update. Neither proves query latency or
event-time freshness without the corresponding evidence.

## Getting started

Install the stable Rust toolchain with [rustup](https://rustup.rs/), then run:

```sh
git clone https://github.com/rohankumardubey/LakeVitals.git
cd LakeVitals
cargo run --locked -- --help
cargo run --locked -- --version
```

Scan the included synthetic Delta table:

```sh
mkdir -p reports
cargo run --locked -- scan --config lakevitals.example.json --format both
```

The scan writes `reports/demo.json` and `reports/demo.html` and exits with code 1
for the fixture's findings. Open the HTML report directly in a browser.
See the [scan guide](docs/scan.md) for options and exit codes and
the [configuration reference](docs/configuration.md) for table and rule settings.
The [POC validation guide](docs/poc-validation.md) shows how to reproduce and
inspect a multi-table scan with known outcomes.

Inspect the included synthetic Delta metadata:

```sh
cargo run --locked --example inspect_local -- tests/fixtures/delta/minimal
```

The example reports snapshot version, schema-field count and active-file count.
Its fixture deliberately has no data files. To inspect your own compatible table,
replace the fixture path with a local table directory. The adapter supports
Parquet tables with reader version 1 and writer version 1 or 2; newer features
are explicitly rejected. See the [reader decision](docs/decisions/0003-local-delta-kernel-reader.md)
for the compatibility boundary and validation details.

Evaluate a small-file policy on the same fixture:

```sh
cargo run --locked --example check_small_files -- tests/fixtures/delta/minimal 1024 1 count 1 2
```

The arguments specify a cutoff of 1,024 bytes, at least one small file, and a
minimum count share of 1/2. Use `bytes` instead of `count` to select byte share.
These are demonstration thresholds, not workload recommendations. The result
includes exact shares, size percentiles and an evidence-backed finding when the
policy is met. Incomplete evidence cannot produce a pass or a full-table finding.
See the [diagnostic semantics](docs/decisions/0004-small-file-diagnostics.md).

Evaluate update recency with an explicit cadence, grace and assessment instant:

```sh
cargo run --locked --example check_recency -- tests/fixtures/delta/minimal 1000 200 5000
```

All values use milliseconds. The fixture's latest commit is at epoch millisecond
200, so assessment at 5,000 measures an age of 4,800 and exceeds the 1,200
millisecond deadline. These synthetic times demonstrate the boundary: equality
passes, greater age produces a finding. Supply `none` as cadence with zero grace
for a table without an update expectation; its check is not assessed. Future
commit timestamps return an error. Missing or partial timestamps cannot produce
a pass. This measures commit recency, including maintenance commits, rather than
event-time freshness. See the [recency semantics](docs/decisions/0005-update-recency-diagnostics.md).

Inspect partition layout with explicit tiny-partition and concentration thresholds:

```sh
cargo run --locked --example check_partitions -- \
  tests/fixtures/delta/minimal 1024 1 2 2 bytes 3 4
```

This example uses a 1,024-byte tiny cutoff, a minimum tiny-partition share of 1/2,
at least two partitions, and a largest-partition byte share of at least 3/4.
Use `files` to assess file concentration instead. The example prints the
observed partition count and aggregate evidence. Incomplete evidence stays
partial. Unpartitioned tables and insufficient samples remain not assessed.
These are demonstration thresholds. Layout concentration does not prove workload
skew or query latency. See the [partition semantics](docs/decisions/0006-partition-layout-diagnostics.md).

For local development:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --all-targets --locked
```

## Architecture

The intended assessment flow is:

```mermaid
flowchart TD
    A[Source metadata] --> B[Normalized snapshot]
    B --> C[Diagnostic rules]
    C --> D[Assessment]
    D --> E[HTML report]
    D --> F[JSON output]
```

The implemented [`model`](src/model/mod.rs) library defines snapshot identity,
nested schemas, active-file metadata, evidence completeness, findings and typed
source errors. Check constructors reject incomplete declared evidence for a
completed result. The public report format remains a future contract.

The [`local Delta adapter`](src/sources/delta/mod.rs) uses Delta Kernel for
consistent snapshot loading and checkpoint replay. It reads table metadata
without opening data files or modifying the source.

The [`checks`](src/checks/mod.rs) library evaluates normalized metadata independently
of storage. File-size profiling, exact ratio comparisons, policy validation and
finding construction have separate responsibilities. File and partition profiles
share nearest-rank distributions. Recency evaluation accepts its assessment time
from the caller and reads no clock.

See the [architecture guide](docs/architecture.md) for component boundaries and
the [contract decision](docs/decisions/0002-internal-assessment-contracts.md) for
the reasoning behind the model.

## Contributing

Contributions should deliver a focused, verifiable improvement. Source
compatibility, reproducible diagnostics and understandable failure states take
priority over adding integrations quickly.

Read the [contribution guide](CONTRIBUTING.md) before starting a change. The
[development plan](docs/ROADMAP.txt) tracks implementation work and acceptance
criteria. AI-assisted contributions also follow [AGENTS.md](AGENTS.md) and the
[agent handoff](docs/ai-handoff.md).

Use [issues](https://github.com/rohankumardubey/LakeVitals/issues) for reproducible
bugs and focused proposals. Include a small synthetic example when reporting
incorrect behavior, and keep private metadata out of attachments.

## License

A distribution license has not yet been selected. Package publication is disabled
while the project establishes its initial contracts and release policy.
