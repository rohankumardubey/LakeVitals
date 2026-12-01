# 0001 — Start with a read-only metadata assessment CLI

Date: 2026-12-01

Status: accepted for the foundation and POC scope.

## Context

The project brief calls for a lightweight lakehouse health report with useful
recommendations. It should eventually work beyond Databricks. Rust is the chosen
implementation language. A full management platform would exceed the brief.

## Decision

- Use the working name LakeVitals and a single Rust Cargo package initially.
- Start with a CLI and local Delta Lake metadata, with no source mutations.
- Separate source adapters, normalized evidence, deterministic rules and reports.
- Plan HTML for people and versioned JSON for integration.
- Add real source support incrementally rather than claiming universal support.
- Keep the initial setup limited to scaffolding, documentation and validation;
  implement assessment behavior through the development roadmap, now maintained
  in `docs/ROADMAP.txt`.

## Consequences

The POC can be demonstrated without cloud credentials or a running service.
Metadata-only assessments have limited visibility into event freshness, business
data quality, query performance and cost. Reports must state those limits and
show incomplete assessments explicitly. Reader compatibility must be established
before live table scanning is considered supported.

The working name is not a trademark or registry clearance. License and public
distribution remain separate decisions before a public release.
