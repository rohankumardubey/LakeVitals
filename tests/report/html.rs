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
    let report = hostile_report();
    let json = report.to_json().unwrap();
    assert_eq!(JsonReport::from_json(&json).unwrap(), report);
    for escaped in [r"\u001b", r"\u007f", r"\u009b", r"\u202e", r"\u2067"] {
        assert!(json.contains(escaped), "missing {escaped}");
    }
    let html = report.to_html();
    for escaped in [
        r"\u{001b}",
        r"\u{007f}",
        r"\u{009b}",
        r"\u{202e}",
        r"\u{2067}",
    ] {
        assert!(html.contains(escaped), "missing {escaped}");
    }
    for output in [&html, &json] {
        assert!(!output.contains(['\x1b', '\x7f', '\u{009b}', '\u{202e}', '\u{2067}']));
        assert!(output.contains("東京 café"));
    }
    let prefix = "&lt;/script&gt;&lt;/style&gt;&lt;script&gt;";
    for index in 0..HOSTILE_FIELDS.len() {
        assert!(html.contains(&format!("marker-{index}:{prefix}")));
    }
    assert!(html.contains("default-src 'none'"));
    assert!(html.contains("<style>"));
    assert_inert_markup(&html);
}

#[test]
#[ignore = "requires LAKEVITALS_TEST_CHROME to point to a Chromium executable"]
fn chromium_parses_hostile_report_text_as_inert_content() {
    let chrome = env::var_os("LAKEVITALS_TEST_CHROME").expect("set LAKEVITALS_TEST_CHROME");
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("hostile.html");
    fs::write(&file, hostile_report().to_html()).unwrap();

    let output = Command::new(chrome)
        .args([
            "--headless",
            "--no-first-run",
            "--disable-background-networking",
            "--no-proxy-server",
            "--host-resolver-rules=MAP * ~NOTFOUND",
            "--dump-dom",
        ])
        .arg(format!(
            "--user-data-dir={}",
            temp.path().join("profile").display()
        ))
        .arg(url::Url::from_file_path(file).unwrap().as_str())
        .output()
        .expect("launch the configured Chromium executable");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let dom = String::from_utf8(output.stdout).unwrap();
    assert!(dom.contains("<title>LakeVitals | Assessment report</title>"));
    assert!(dom.contains("marker-0:&lt;/script&gt;&lt;/style&gt;&lt;script&gt;"));
    assert!(dom.contains("東京 café"));
    assert_inert_markup(&dom);
}

fn assert_inert_markup(markup: &str) {
    for active in [
        "<script",
        "<img",
        "<iframe",
        "<link",
        r#" data-report-probe="ran""#,
    ] {
        assert!(
            !markup.contains(active),
            "unexpected active markup {active}"
        );
    }
    let mut links = markup.split("href=\"").skip(1).peekable();
    assert!(links.peek().is_some());
    assert!(links.all(|attribute| attribute.starts_with('#')));
}

const HOSTILE_FIELDS: &[&str] = &[
    "/tool_version",
    "/tables/0/identity/table_id",
    "/tables/0/identity/source_id",
    "/tables/0/snapshot/revision",
    "/tables/0/snapshot/adapter_version",
    "/tables/0/checks/0/context/rule_id",
    "/tables/0/checks/0/context/policy_revision",
    "/tables/0/checks/0/evidence/0/metric",
    "/tables/0/checks/0/findings/0/observation",
    "/tables/0/checks/0/findings/0/likely_impact",
    "/tables/0/checks/0/findings/0/recommendation",
    "/tables/0/checks/0/findings/0/limitations/0",
    "/tables/0/checks/0/findings/0/thresholds/0/metric",
    "/tables/2/skipped_checks/0/policy_id",
];

fn hostile_report() -> JsonReport {
    let mut wire: Value = serde_json::from_str(&mixed_report().to_json().unwrap()).unwrap();
    let payload = concat!(
        r#"</script></style><script>document.documentElement.dataset.reportProbe='ran'</script>"#,
        r#"<img src='data:,' onerror="document.documentElement.dataset.reportProbe='ran'">"#,
        r#"<a href='javascript:void(0)'><iframe src='https://example.invalid/fixture'></iframe>&"#,
        "\x1b[31m\x7f\u{009b}\u{202e}\u{2067}東京 café"
    );
    for (index, field) in HOSTILE_FIELDS.iter().enumerate() {
        *wire.pointer_mut(field).unwrap() = json!(format!("marker-{index}:{payload}"));
    }
    JsonReport::from_json(&wire.to_string()).unwrap()
}
use std::{env, fs, process::Command};
