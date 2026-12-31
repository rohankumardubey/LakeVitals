use lakevitals::{
    diagnostics::{DiagnosticInput, DiagnosticRunner, RulePolicies},
    model::{TableAssessment, UnixMillis},
    report::{JsonReport, ReportTarget},
    summary::AssessmentSummary,
};
use serde_json::{Value, json};

use super::{
    diagnostic_snapshots::snapshot,
    support::{mixed_report, mixed_run},
};

#[test]
fn html_uses_shared_counts_original_finding_order_and_exact_evidence() {
    let report = mixed_report();
    let html = report.to_html();
    assert_eq!(report.to_html(), html);
    assert!(html.contains("Incomplete assessment"));
    assert!(html.contains("2<span> / 3 requested</span>"));
    assert!(html.contains("3<span> / 9 selected</span>"));
    assert!(html.contains("<dt>Skipped after source failure</dt><dd>3</dd>"));
    assert!(html.contains("File sizes or inventory coverage are incomplete."));
    assert!(html.contains("The commit timestamp is 1 ms after the assessment time."));
    assert!(html.contains("Source metadata access was denied."));
    assert!(html.contains("The table is not partitioned."));
    assert!(html.contains("<caption>Measured evidence</caption>"));
    assert!(html.contains("<caption>Policy thresholds</caption>"));
    assert!(html.contains(
        "<th scope=\"row\"><code>small_file_count_share</code></th><td>1 / 2</td><td>Complete</td>"
    ));
    assert!(html.contains(
        "<th scope=\"row\"><code>measured_bytes</code></th><td>128 bytes</td><td>Partial."
    ));

    let (_, findings) = html.split_once(r#"<ol class="finding-list">"#).unwrap();
    let (findings, _) = findings.split_once("</ol>").unwrap();
    let mut previous = 0;
    for &rank in &report.summary().prioritized_findings {
        let finding = report.finding(rank).unwrap();
        let observation = findings[previous..].find(&finding.observation).unwrap();
        previous += observation + finding.observation.len();
        let link = format!(
            "href=\"#table-{}-check-{}\"",
            rank.table_index + 1,
            rank.check_index + 1
        );
        assert!(findings[previous..].contains(&link));
    }
}

#[test]
fn empty_all_failed_and_unconfigured_loaded_tables_have_explicit_distinct_messages() {
    let policies = RulePolicies::default();
    let runner = DiagnosticRunner::new(&policies, UnixMillis(5_000));
    let empty = runner.run([]);
    let report = JsonReport::from_summary(&AssessmentSummary::from_run(&empty), &[]).unwrap();
    assert!(report.to_html().contains("No tables requested"));
    assert!(
        report
            .to_html()
            .contains("There are no table results in this report.")
    );

    let mut failed = mixed_run();
    failed
        .tables
        .retain(|entry| matches!(entry, TableAssessment::Failed { .. }));
    let sources = [ReportTarget::new("source")];
    let report = JsonReport::from_summary(&AssessmentSummary::from_run(&failed), &sources).unwrap();
    let html = report.to_html();
    assert!(html.contains("No tables loaded"));
    assert!(html.contains("Checks skipped after source failure"));
    assert!(html.contains("failed-table"));

    let source = snapshot("loaded-without-checks", &[], 0);
    let unconfigured = runner.run([DiagnosticInput::Loaded(&source)]);
    let report =
        JsonReport::from_summary(&AssessmentSummary::from_run(&unconfigured), &sources).unwrap();
    assert!(report.to_html().contains("No checks selected"));
    assert!(
        report
            .to_html()
            .contains("No diagnostic checks were selected for this table.")
    );
}

#[test]
fn imported_report_strings_are_text_and_links_are_internal() {
    let mut wire: Value = serde_json::from_str(&mixed_report().to_json().unwrap()).unwrap();
    let payload = r#"</style><script src="https://invalid.example/probe"></script><a href='javascript:alert(1)'>&"#;
    let fields = [
        "/tool_version",
        "/tables/0/identity/table_id",
        "/tables/0/identity/source_id",
        "/tables/0/checks/0/context/policy_revision",
        "/tables/0/checks/0/evidence/0/metric",
        "/tables/0/checks/0/findings/0/observation",
        "/tables/0/checks/0/findings/0/recommendation",
        "/tables/0/checks/0/findings/0/limitations/0",
    ];
    for (index, field) in fields.iter().enumerate() {
        *wire.pointer_mut(field).unwrap() = json!(format!("marker-{index}:{payload}"));
    }
    let html = JsonReport::from_json(&wire.to_string()).unwrap().to_html();

    let escaped = "&lt;/style&gt;&lt;script src=&quot;https://invalid.example/probe&quot;&gt;&lt;/script&gt;&lt;a href=&#39;javascript:alert(1)&#39;&gt;&amp;";
    for index in 0..fields.len() {
        assert!(html.contains(&format!("marker-{index}:{escaped}")));
    }
    assert!(!html.contains("<script"));
    assert!(!html.contains("<a href='javascript:"));
    assert!(html.contains("default-src 'none'"));
    assert!(html.contains("<style>"));
    assert!(
        html.split("href=\"")
            .skip(1)
            .all(|attribute| attribute.starts_with('#'))
    );
    assert!(!html.contains("<link"));
}
