mod findings;
mod labels;
mod tables;

use std::fmt::{self, Write};

use crate::disclosure::is_display_control;

use super::JsonReport;

const STYLES: &str = include_str!("report.css");

/// Dynamic strings are text only. Links and element IDs are built from numeric
/// positions in the report, never from identifiers or other report strings.
struct Text<'a>(&'a str);

impl fmt::Display for Text<'_> {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut start = 0;
        for (index, ch) in self.0.char_indices() {
            let entity = match ch {
                '&' => "&amp;",
                '<' => "&lt;",
                '>' => "&gt;",
                '"' => "&quot;",
                '\'' => "&#39;",
                _ if is_display_control(ch) => {
                    out.write_str(&self.0[start..index])?;
                    write!(out, "\\u{{{:04x}}}", u32::from(ch))?;
                    start = index + ch.len_utf8();
                    continue;
                }
                _ => continue,
            };
            out.write_str(&self.0[start..index])?;
            out.write_str(entity)?;
            start = index + ch.len_utf8();
        }
        out.write_str(&self.0[start..])
    }
}

pub(super) fn render(report: &JsonReport) -> String {
    let mut html = String::new();
    document(&mut html, report).expect("formatting into a String is infallible");
    html
}

fn document(html: &mut String, report: &JsonReport) -> fmt::Result {
    write!(
        html,
        r##"<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'">
<title>LakeVitals | Assessment report</title>
<style>{STYLES}</style></head>
<body><a class="skip" href="#main">Skip to report</a>
<header class="masthead"><div class="shell masthead-inner">
<strong>LakeVitals</strong>
<nav aria-label="Report sections"><a href="#coverage">Coverage</a><a href="#findings">Findings</a><a href="#tables">Tables</a></nav>
</div></header>
<main class="shell" id="main" tabindex="-1">
<section class="intro" aria-labelledby="report-title">
<p class="eyebrow">Lakehouse diagnostics</p><h1 id="report-title">Assessment report</h1>
<p>Assessment time <code>{}</code> ms since Unix epoch (UTC)</p>
<p class="version">Report schema {} &middot; Model {} &middot; LakeVitals <code>{}</code></p>
</section>"##,
        report.assessed_at_utc_ms(),
        report.schema_version(),
        report.model_version(),
        Text(report.tool_version())
    )?;
    coverage(html, report)?;
    findings::render(html, report)?;
    tables::render(html, report)?;
    html.push_str("</main></body></html>\n");
    Ok(())
}

fn coverage(html: &mut String, report: &JsonReport) -> fmt::Result {
    let summary = report.summary();
    let t = &summary.tables;
    let c = &summary.checks;
    let (tone, status, explanation) = if report.tables().is_empty() {
        (
            "neutral",
            "No tables requested",
            "This report has no table results.",
        )
    } else if t.loaded.0 == 0 {
        (
            "critical",
            "No tables loaded",
            "See the table results for source failures and skipped checks.",
        )
    } else if c.selected.0 == 0 {
        (
            "neutral",
            "No checks selected",
            "Loading a table alone does not provide diagnostic coverage.",
        )
    } else if t.failed.0 > 0
        || c.completed.0 < c.selected.0
        || t.loaded_without_selected_checks.0 > 0
    {
        (
            "warning",
            "Incomplete assessment",
            "Findings reflect the available evidence. Inspect the table results for gaps.",
        )
    } else if !summary.prioritized_findings.is_empty() {
        (
            "warning",
            "Findings reported",
            "Review the prioritized findings and their supporting evidence.",
        )
    } else {
        (
            "neutral",
            "Selected checks completed",
            "No findings were reported by the selected checks.",
        )
    };
    write!(
        html,
        r#"<section id="coverage" aria-labelledby="coverage-title">
<div class="section-head"><h2 id="coverage-title">Assessment coverage</h2></div>
<div class="status-banner {tone}"><strong>{status}</strong><p>{explanation}</p></div>
<dl class="overview-grid">"#
    )?;
    for (label, value, total, unit) in [
        ("Tables loaded", t.loaded.0, t.requested.0, "requested"),
        ("Checks completed", c.completed.0, c.selected.0, "selected"),
    ] {
        write!(
            html,
            r#"<div class="stat"><dt>{label}</dt><dd>{value}<span> / {total} {unit}</span></dd></div>"#
        )?;
    }
    write!(
        html,
        r#"<div class="stat"><dt>Prioritized findings</dt><dd>{}</dd></div></dl>
<dl class="coverage-grid">"#,
        summary.prioritized_findings.len()
    )?;
    for (label, value) in [
        ("Failed tables", t.failed.0),
        ("Tables with completed checks", t.with_completed_checks.0),
        (
            "Loaded tables with no checks",
            t.loaded_without_selected_checks.0,
        ),
        ("Checks on loaded tables", c.on_loaded_tables.0),
        ("Passed checks", c.passed.0),
        ("Checks with findings", c.with_findings.0),
        ("Partial checks", c.partial.0),
        ("Not assessed", c.not_assessed.0),
        ("Check errors", c.errors.0),
        ("Skipped after source failure", c.skipped_source_failure.0),
    ] {
        write!(html, "<div><dt>{label}</dt><dd>{value}</dd></div>")?;
    }
    html.push_str("</dl></section>");
    Ok(())
}

fn table_identity(table: &super::ReportTable) -> &super::ReportIdentity {
    match table {
        super::ReportTable::Loaded { identity, .. }
        | super::ReportTable::SourceFailed { identity, .. } => identity,
    }
}

fn table_name(identity: &super::ReportIdentity) -> &str {
    identity.table_id.as_deref().unwrap_or("Table ID withheld")
}
