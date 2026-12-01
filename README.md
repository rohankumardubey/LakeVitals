# LakeVitals

**A health check for your lakehouse.**

LakeVitals is a Rust project for assessing lakehouse table health and producing
evidence-backed recommendations. The goal is to help an engineer answer:

> Which tables need attention, why, and what should I do next?

The product is a lightweight, read-only assessment tool. Its planned workflow is:

```text
Table metadata → health checks → prioritized findings → HTML + JSON report
```

## Current status

**Metadata contracts implemented. No live table scanning yet.** The CLI supports
help and version output. The library now defines versioned metadata, evidence,
findings, assessment coverage and source errors, with focused contract tests.
Source readers, diagnostic rules and reports remain planned. This repository
also includes the roadmap, architecture, AI guidance and GitHub Actions workflow.

Working name: **LakeVitals**. Original project name: LakehouseHealth.
The name has not been checked for trademark or package-registry availability.

## Product scope

Start with **local Delta Lake tables**, then extend through source adapters.
This gives us a practical POC without requiring a Databricks workspace or cloud
credentials. Databricks, cloud storage, and Iceberg are extension candidates;
they are not supported by this initial scaffold.

| Assessment | Planned result | Phase |
| --- | --- | --- |
| Inventory | Format, schema, partition columns, active file count and bytes | POC |
| Small files | File-size distribution and configurable compaction candidates | POC |
| Update recency | Last commit compared with an explicitly configured cadence | POC |
| Partition layout | Tiny partitions, excessive counts and uneven file/byte distribution | POC |
| Recommendations | Severity, measured evidence, likely impact and a suggested action | POC |
| Reports | Portable HTML and versioned JSON, including assessment coverage | POC |
| Schema changes | Added, removed and changed columns between comparable scans | MVP |
| Maintenance | Format-aware metadata/history growth and retention checks | MVP |
| Comparisons | New, resolved and worsening findings between runs | MVP |
| Policies | Table-specific expectations, thresholds and exclusions | MVP |
| Source usability | Discovery, filters, capability checks and access diagnostics | MVP |

No automatic compaction, vacuum, deletion, or other source mutations are in
the initial scope. Full lineage, governance, streaming monitoring, a hosted UI,
AI-generated diagnosis, and exact cost-saving claims are deferred.

## Quick start

Install the stable Rust toolchain using [rustup](https://rustup.rs/), then:

```sh
git clone https://github.com/rohankumardubey/LakeVitals.git
cd LakeVitals
cargo run -- --help
cargo run -- --version
```

For the existing local checkout, open the renamed `LakeVitals` folder and run
the same Cargo commands. The toolchain file requests rustfmt and Clippy.
There are no third-party Rust dependencies at this stage.

**`scan` is not implemented.** Unknown commands exit with code 2; they never
pretend that an assessment succeeded.

Run the same Rust checks as CI:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --all-targets --locked
```

## Roadmap

Milestones are ordered by dependency rather than promised dates. Only checked
items are delivered. Pick one unchecked task for each focused contribution.

### Phase 0: foundation

- [x] Name and initialize the Rust/Git repository.
- [x] Add an honest CLI entry point and smoke tests.
- [x] Document product scope, architecture and contributor workflow.
- [x] Add reusable project AI skills and a handoff guide.
- [x] Define CI and GitHub issue/PR templates.

Exit criterion: a colleague can clone the project, run checks, and identify
the next task without needing the original conversation.

### Phase 1: metadata contract and local Delta reader

- [x] Define a versioned normalized snapshot and capability/coverage model.
- [x] Define finding, evidence, assessment-status and scan-error types.
- [ ] Select and record a maintained Delta Rust reader after compatibility evaluation.
- [ ] Load a consistent active snapshot from an explicit local table path.
- [ ] Collect schema, partitions, active file sizes and available commit metadata.
- [ ] Build synthetic fixtures: healthy, fragmented, empty, missing metadata,
      checkpoint-based, unsupported feature and unreadable table.
- [ ] Distinguish access failures, invalid tables and unsupported features.

Exit criterion: inventory matches fixture expectations, including checkpoints
and removed files; unsupported features produce explicit diagnostics.

### Phase 2: health checks

- [ ] Add configurable small-file count/byte ratios and size distributions.
- [ ] Add update-recency checks using an expected cadence and injected scan time.
- [ ] Add partition file/byte distribution and tiny-partition checks.
- [ ] Attach rule IDs, severity, thresholds, evidence and qualified actions.
- [ ] Test boundaries, empty tables, unavailable metadata and healthy controls.

Exit criterion: each finding is reproducible from its evidence; missing evidence
is shown as not assessed or partial rather than passed.

### Phase 3: usable POC

- [ ] Add a `scan` command and a documented configuration format.
- [ ] Produce versioned JSON and self-contained HTML from the same assessment.
- [ ] Display tables assessed, checks skipped, errors and findings by priority.
- [ ] Escape source-derived content in HTML and redact secrets from diagnostics.
- [ ] Document report paths, exit codes and a repeatable synthetic-data demo.
- [ ] Validate an end-to-end report against independently known fixture results.

Exit criterion: assess a small local collection containing healthy and problematic
tables; another engineer can trace every finding to evidence and an action.

### Phase 4: MVP

- [ ] Save scan history and compare only compatible versions and policies.
- [ ] Detect schema changes and format-specific maintenance risks.
- [ ] Add per-table policy overrides, discovery and table filters.
- [ ] Add one additional source environment based on real user needs.
- [ ] Handle partial failures, bounded concurrency and large-table metadata limits.
- [ ] Validate with representative tables and document the support matrix.
- [ ] Select a license and release/distribution approach before public release.

Exit criterion: users can repeat an assessment in one documented environment,
interpret changes, and distinguish healthy results from incomplete scans.

### Later: guided by usage

Iceberg, additional cloud/catalog adapters, event-time freshness, query-history
evidence, scheduled execution, and a thin UI can follow validated demand.

## Technical direction

| Area | Decision |
| --- | --- |
| Implementation | Rust 2024 edition, stable toolchain, Cargo |
| Initial interface | CLI; defer a web service |
| First source | Local Delta Lake tables, metadata reads only |
| Assessment | Deterministic rules over a normalized snapshot |
| Output | Planned self-contained HTML and versioned JSON |
| Configuration | Planned file-based policies; format selected in Phase 3 |
| Persistence | Planned local report/scan files; no database required for POC |
| CI | GitHub Actions: formatting, Clippy and tests |

Add dependencies when a milestone needs them. Evaluate Delta readers against
protocol features and checkpoint handling before choosing one. Keep source
adapters separate from rule logic so platform independence can grow incrementally.
See [architecture](docs/architecture.md) and [initial decision](docs/decisions/0001-metadata-first-cli.md).

The implemented contracts live in `src/model/`: normalized snapshots preserve
schema, active file metadata, partition values, revision identity and timestamp
provenance. `Metadata<T>` explicitly separates complete, partial and unavailable
values. Validated check constructors prevent empty or incomplete declared
evidence from producing a completed pass. Rules must still declare all required
evidence and correctly interpret it. The model version is internal; a public
JSON schema has not been frozen. See the [contract decision](docs/decisions/0002-internal-assessment-contracts.md).

## What findings must mean

- Commit recency is not event-time freshness or proof that a pipeline is healthy.
- File/partition layout suggests performance risks; it does not prove query slowness.
- Null counts or row counts are usable only when the source provides suitable,
  complete statistics. Missing statistics are not zeroes.
- Report passed, finding, not assessed, partial and error outcomes explicitly.
- Cleanup suggestions must account for retention and recovery requirements;
  the application does not execute them.
- Avoid an aggregate health score until its meaning and coverage are defined.

## Working with a colleague or AI assistant

Start with [AGENTS.md](AGENTS.md), then [the AI handoff](docs/ai-handoff.md).
The repository includes two portable skills:

- [`lakevitals-build`](.agents/skills/lakevitals-build/SKILL.md): implement a focused roadmap task.
- [`lakevitals-health-check`](.agents/skills/lakevitals-health-check/SKILL.md): design or review a diagnostic rule.

Tools that discover `.agents/skills` can load them directly. For other assistants,
provide the relevant `SKILL.md` as context. Claude and GitHub Copilot have small
entry-point files that refer back to the shared guidance.

Suggested next task:

> Read AGENTS.md and use the lakevitals-build skill. Implement only Phase 1's
> reader selection task: evaluate a maintained Delta Rust reader against the
> current metadata contracts, checkpoint/removal semantics and supported protocol
> features. Record the compatibility decision before implementing the adapter.

Work on a local `feat/<issue>` branch. Leave changes uncommitted for manual review,
commit and push; never push directly to `main`. See AGENTS.md for this workflow.

See [CONTRIBUTING.md](CONTRIBUTING.md) for branch and PR conventions.

## References

- [Delta transaction protocol](https://github.com/delta-io/delta/blob/master/PROTOCOL.md)
- [Iceberg Rust](https://rust.iceberg.apache.org/)
- [Rust edition guide](https://doc.rust-lang.org/edition-guide/editions/creating-a-new-project.html)
- [Cargo continuous integration](https://doc.rust-lang.org/cargo/guide/continuous-integration.html)
