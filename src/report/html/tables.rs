use std::fmt::{self, Write};

use super::super::{
    JsonReport, ReportCheck, ReportContext, ReportDetails, ReportMetadata, ReportOutcome,
    ReportTable,
};
use super::{Text, findings, labels, table_identity, table_name};

pub(super) fn render(html: &mut String, report: &JsonReport) -> fmt::Result {
    html.push_str(r#"<section id="tables" aria-labelledby="tables-title"><div class="section-head"><h2 id="tables-title">Table results</h2></div>"#);
    if report.tables().is_empty() {
        html.push_str(
            r#"<p class="surface">There are no table results in this report.</p></section>"#,
        );
        return Ok(());
    }

    html.push_str(r#"<nav aria-label="Table index"><ul class="table-links">"#);
    for (index, table) in report.tables().iter().enumerate() {
        write!(
            html,
            r##"<li><a href="#table-{}">{}. {}</a></li>"##,
            index + 1,
            index + 1,
            Text(table_name(table_identity(table)))
        )?;
    }
    html.push_str("</ul></nav>");

    for (index, table) in report.tables().iter().enumerate() {
        let number = index + 1;
        let id = table_identity(table);
        let (status, tone) = match table {
            ReportTable::Loaded { .. } => ("Loaded", "neutral"),
            ReportTable::SourceFailed { .. } => ("Source failed", "critical"),
        };
        write!(
            html,
            r#"<article class="surface" id="table-{number}" tabindex="-1" aria-labelledby="table-{number}-title">
<div class="entry-head"><h3 id="table-{number}-title">{number}. {}</h3><span class="badge {tone}">{status}</span></div>
<dl class="record"><div><dt>Source</dt><dd><code>{}</code></dd></div><div><dt>Format</dt><dd>{}</dd></div>"#,
            Text(table_name(id)),
            Text(&id.source_id),
            labels::format(id.format)
        )?;
        match table {
            ReportTable::Loaded {
                snapshot, checks, ..
            } => {
                write!(
                    html,
                    "<div><dt>Revision</dt><dd><code>{}</code></dd></div>+<div><dt>Collected (UTC epoch ms)</dt><dd><code>{}</code></dd></div>+<div><dt>Adapter</dt><dd><code>{}</code></dd></div>+<div><dt>Adapter version</dt><dd><code>{}</code></dd></div></dl>",
                    Text(snapshot.revision.as_deref().unwrap_or("Withheld")),
                    snapshot.collected_at_utc_ms.0,
                    Text(snapshot.adapter_name.as_deref().unwrap_or("Withheld")),
                    Text(snapshot.adapter_version.as_deref().unwrap_or("Withheld"))
                )?;
                if checks.is_empty() {
                    html.push_str("<p>No diagnostic checks were selected for this table.</p>");
                } else {
                    html.push_str(r#"<ul class="check-list">"#);
                    for (check_index, check) in checks.iter().enumerate() {
                        render_check(html, check, number, check_index + 1)?;
                    }
                    html.push_str("</ul>");
                }
            }
            ReportTable::SourceFailed {
                error,
                skipped_checks,
                ..
            } => {
                write!(html, "</dl><p>{}</p>", labels::source_error(*error))?;
                if skipped_checks.is_empty() {
                    html.push_str("<p>No checks were selected for this source.</p>");
                } else {
                    html.push_str(
                        "<details open><summary>Checks skipped after source failure</summary><ul>",
                    );
                    for check in skipped_checks {
                        html.push_str("<li>");
                        context(html, check)?;
                        html.push_str("</li>");
                    }
                    html.push_str("</ul></details>");
                }
            }
        }
        html.push_str("</article>");
    }
    html.push_str("</section>");
    Ok(())
}

fn render_check(
    html: &mut String,
    check: &ReportCheck,
    table_number: usize,
    check_number: usize,
) -> fmt::Result {
    let rule_id = check
        .context
        .rule_id
        .as_deref()
        .unwrap_or("Rule ID withheld");
    let label = match rule_id {
        "layout.small-files" => "Small files",
        "updates.recency" => "Update recency",
        "layout.partitions" => "Partition layout",
        _ => rule_id,
    };
    let (status, tone) = labels::outcome(check.outcome);
    write!(
        html,
        r#"<li class="check" id="table-{table_number}-check-{check_number}" tabindex="-1">
<div class="entry-head"><h4>{}</h4><span class="badge {tone}">{status}</span></div>"#,
        Text(label)
    )?;
    match check.outcome {
        ReportOutcome::NotAssessed { reason } => {
            write!(html, "<p>{}</p>", labels::Unavailable(reason))?
        }
        ReportOutcome::Partial { reason } => write!(html, "<p>{}</p>", labels::reason(reason))?,
        ReportOutcome::Error { error } => write!(html, "<p>{}</p>", labels::RuleError(error))?,
        ReportOutcome::Passed | ReportOutcome::Findings => {}
    }
    write!(
        html,
        "<details><summary>Policy and evidence for {}</summary>",
        Text(label)
    )?;
    context(html, &check.context)?;
    if check.evidence.is_empty() {
        html.push_str("<p>No measured evidence was attached to this check.</p>");
        if let Some(details) = &check.details {
            profile_note(html, details)?;
        }
    } else {
        evidence(html, check)?;
    }
    for finding in &check.findings {
        findings::detail(html, finding)?;
    }
    html.push_str("</details></li>");
    Ok(())
}

fn context(html: &mut String, context: &ReportContext) -> fmt::Result {
    html.push_str(r#"<dl class="record">"#);
    for (label, value) in [
        ("Rule", context.rule_id.as_deref()),
        ("Rule version", context.rule_version.as_deref()),
        ("Policy", context.policy_id.as_deref()),
        ("Policy revision", context.policy_revision.as_deref()),
    ] {
        write!(
            html,
            "<div><dt>{label}</dt><dd><code>{}</code></dd></div>",
            Text(value.unwrap_or("Withheld"))
        )?;
    }
    html.push_str("</dl>");
    Ok(())
}

fn evidence(html: &mut String, check: &ReportCheck) -> fmt::Result {
    html.push_str("<table><caption>Measured evidence</caption><thead><tr>+<th scope=\"col\">Metric</th><th scope=\"col\">Value</th>+<th scope=\"col\">Coverage</th><th scope=\"col\">Provenance</th></tr></thead><tbody>");
    for item in &check.evidence {
        write!(
            html,
            "<tr><th scope=\"row\"><code>{}</code></th>",
            Text(&item.metric)
        )?;
        match &item.value {
            ReportMetadata::Complete { value } => {
                write!(html, "<td>{}</td><td>Complete</td>", labels::Metric(value))?
            }
            ReportMetadata::Partial { value, reason } => write!(
                html,
                "<td>{}</td><td>Partial. {}</td>",
                labels::Metric(value),
                labels::reason(*reason)
            )?,
            ReportMetadata::Unavailable { reason } => write!(
                html,
                "<td>Unavailable</td><td>{}</td>",
                labels::Unavailable(*reason)
            )?,
        }
        write!(
            html,
            "<td>{}</td></tr>",
            labels::provenance(item.provenance)
        )?;
    }
    html.push_str("</tbody></table>");
    Ok(())
}

// Some checks retain a measured profile even when no assessment evidence was
// attached, such as a known zero-byte population with an undefined byte share.
fn profile_note(html: &mut String, details: &ReportDetails) -> fmt::Result {
    match details {
        ReportDetails::SmallFiles { profile } => profile_value(html, profile, |html, value| {
            write!(
                html,
                "{} observed files, {} sized files, {} measured bytes.",
                value.observed_files.0, value.sized_files.0, value.measured_bytes.0
            )
        }),
        ReportDetails::Partitions { profile } => profile_value(html, profile, |html, value| {
            write!(
                html,
                "{} observed partitions, {} fully sized partitions, {} measured bytes.",
                value.observed_partitions.0, value.fully_sized_partitions.0, value.measured_bytes.0
            )
        }),
        ReportDetails::Recency { age_ms } => profile_value(html, age_ms, |html, value| {
            write!(html, "Age {} ms.", value.0)
        }),
    }
}

fn profile_value<T>(
    html: &mut String,
    metadata: &ReportMetadata<T>,
    value_text: impl FnOnce(&mut String, &T) -> fmt::Result,
) -> fmt::Result {
    html.push_str("<p><strong>Profile:</strong> ");
    match metadata {
        ReportMetadata::Complete { value } => value_text(html, value)?,
        ReportMetadata::Partial { value, reason } => {
            value_text(html, value)?;
            write!(html, " Partial. {}", labels::reason(*reason))?;
        }
        ReportMetadata::Unavailable { reason } => {
            write!(html, "Unavailable. {}", labels::Unavailable(*reason))?
        }
    }
    html.push_str("</p>");
    Ok(())
}
