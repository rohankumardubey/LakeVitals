use std::fmt::{self, Write};

use super::super::{JsonReport, ReportFinding};
use super::{Text, labels, table_identity, table_name};

pub(super) fn render(html: &mut String, report: &JsonReport) -> fmt::Result {
    html.push_str(r#"<section id="findings" aria-labelledby="findings-title"><div class="section-head"><h2 id="findings-title">Prioritized findings</h2></div>"#);
    let order = &report.summary().prioritized_findings;
    if order.is_empty() {
        html.push_str(r#"<p class="surface">No findings were recorded. See assessment coverage for checks that did not complete.</p>"#);
    } else {
        html.push_str(r#"<ol class="finding-list">"#);
        for &reference in order {
            let Some(finding) = report.finding(reference) else {
                continue;
            };
            let identity = table_identity(&report.tables()[reference.table_index]);
            let (severity, tone) = labels::severity(finding.severity);
            write!(
                html,
                r##"<li><div class="entry-head"><span class="badge {tone}">{severity}</span><span class="muted">{}</span></div>
<div class="finding-content"><h3>{}</h3><p><strong>Recommended action:</strong> {}</p></div>
<a href="#table-{}-check-{}">View rule evidence for this finding</a></li>"##,
                Text(table_name(identity)),
                Text(&finding.observation),
                Text(&finding.recommendation),
                reference.table_index + 1,
                reference.check_index + 1
            )?;
        }
        html.push_str("</ol>");
    }
    html.push_str("</section>");
    Ok(())
}

pub(super) fn detail(html: &mut String, finding: &ReportFinding) -> fmt::Result {
    let (severity, tone) = labels::severity(finding.severity);
    write!(
        html,
        r#"<div class="finding-detail finding-content"><div class="entry-head">
<span class="badge {tone}">{severity}</span><h4>{}</h4></div>
<p><strong>Likely impact:</strong> {}</p><p><strong>Recommended action:</strong> {}</p>"#,
        Text(&finding.observation),
        Text(&finding.likely_impact),
        Text(&finding.recommendation)
    )?;
    if !finding.thresholds.is_empty() {
        html.push_str("<table><caption>Policy thresholds</caption><thead><tr><th scope=\"col\">Metric</th><th scope=\"col\">Comparison</th><th scope=\"col\">Threshold</th></tr></thead><tbody>");
        for threshold in &finding.thresholds {
            write!(
                html,
                "<tr><th scope=\"row\"><code>{}</code></th><td>{}</td><td>{}</td></tr>",
                Text(&threshold.metric),
                labels::comparison(threshold.comparison),
                labels::Metric(&threshold.value)
            )?;
        }
        html.push_str("</tbody></table>");
    }
    if !finding.limitations.is_empty() {
        html.push_str("<p><strong>Limitations</strong></p><ul>");
        for limitation in &finding.limitations {
            write!(html, "<li>{}</li>", Text(limitation))?;
        }
        html.push_str("</ul>");
    }
    html.push_str("</div>");
    Ok(())
}
