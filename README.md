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
Save local assessment history to compare compatible runs.
Runnable examples demonstrate the individual diagnostics.
There is no supported release or published package today.

## Design principles

**Evidence before conclusions.** Findings carry measured values, policy context
and limitations. Missing metadata stays distinct from a healthy result.

**Read-only assessment.** The scanner inspects table metadata and recommends
actions. Compaction, cleanup and other table mutations stay outside the
assessment workflow.

**A portable core.** Source adapters, domain contracts, diagnostic rules and
renderers have separate responsibilities. The first adapter reads local Delta Lake
metadata; additional environments will follow validated source support.

**Useful, qualified recommendations.** File layout can suggest performance risks.
Commit recency can reveal an overdue update. Neither proves query latency or
event-time freshness without the corresponding evidence.

## Getting started

Install stable Rust with [rustup](https://rustup.rs/) and scan the included
synthetic Delta table.

```sh
git clone https://github.com/rohankumardubey/LakeVitals.git
cd LakeVitals
mkdir -p reports
cargo run --locked -- scan --config lakevitals.example.json --format both
```

Open `reports/demo.html` in a browser or read `reports/demo.json`. The scan
exits with code `1` because all selected checks completed with findings.

- [Scan guide](docs/scan.md) covers supported sources, configuration examples, report paths, and exit codes.
- [POC validation](docs/poc-validation.md) reproduces healthy, findings-only, and incomplete scans.
- [Assessment history](docs/history.md) saves and compares repeat scans.
- [Diagnostic examples](docs/diagnostic-examples.md) run the metadata reader and checks individually.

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
completed result. The [JSON report contract](docs/json-report.md) defines the
public report format.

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
