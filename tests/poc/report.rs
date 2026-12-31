use lakevitals::report::JsonReport;
use serde_json::{Value, json};

use super::{
    checks,
    expected::{self, RULES, Scenario, Table},
    fixtures::Timestamps,
};

pub fn verify(
    scenario: &Scenario,
    times: Timestamps,
    json: &str,
    html: &str,
    stdout: &str,
    stderr: &str,
) {
    JsonReport::from_json(json).expect("document must conform to the public wire contract");
    let document: Value = serde_json::from_str(json).unwrap();
    assert_eq!(document["schema_version"], 1);
    let assessment_time = document["assessed_at_utc_ms"].as_str().unwrap();
    let assessed_at: i64 = assessment_time.parse().unwrap();
    assert!(html.contains(&format!("Assessment time <code>{assessment_time}</code>")));
    assert_offline(html);
    assert_overview(scenario, &document["summary"], html, stdout);

    let reports = document["tables"].as_array().unwrap();
    assert_eq!(reports.len(), scenario.tables.len());
    let articles: Vec<_> = html.split("<article class=\"surface\"").skip(1).collect();
    assert_eq!(articles.len(), scenario.tables.len());
    let mut diagnostics = Vec::new();
    for (index, ((id, table), article)) in scenario
        .tables
        .iter()
        .zip(reports)
        .zip(articles)
        .enumerate()
    {
        let number = index + 1;
        let article = article.split_once("</article>").unwrap().0;
        assert_eq!(
            table["identity"],
            json!({"source_id": "local-delta", "table_id": id, "format": "delta"}),
            "table {number}"
        );
        assert!(article.contains(&format!(r#"id="table-{number}-title">{number}. {id}</h3>"#)));
        assert!(article.contains("<code>local-delta</code>"));
        match expected::table(id) {
            Table::Loaded(loaded) => {
                assert_eq!(table["status"], "loaded", "{id}");
                assert_eq!(table["snapshot"]["revision"], loaded.revision, "{id}");
                assert_eq!(
                    table["snapshot"]["collected_at_utc_ms"], assessment_time,
                    "{id}"
                );
                assert!(article.contains(">Loaded</span>"));
                assert!(article.contains(&format!(
                    "<dt>Revision</dt><dd><code>{}</code>",
                    loaded.revision
                )));
                checks::verify_loaded(table, article, number, times, assessed_at, &loaded);
            }
            Table::Failed { code, message } => {
                assert_eq!(table["status"], "source_failed", "{id}");
                assert_eq!(table["error"], code, "{id}");
                assert!(table.get("snapshot").is_none());
                assert!(table.get("checks").is_none());
                assert!(article.contains(">Source failed</span>"));
                assert!(article.contains(&format!("<p>{message}</p>")));
                assert!(article.contains("Checks skipped after source failure"));
                assert!(!article.contains("class=\"check\""));
                let skipped = table["skipped_checks"].as_array().unwrap();
                assert_eq!(skipped.len(), RULES.len());
                for (context, rule) in skipped.iter().zip(&RULES) {
                    checks::assert_context(context, article, rule);
                }
                diagnostics.push(format!("Table {number} ({id}): {message}"));
            }
        }
    }

    if scenario.exit == 3 {
        let skipped = (scenario.tables.len() - scenario.loaded) * RULES.len();
        diagnostics.push(format!("Assessment incomplete. Partial: 0. Not assessed: {}. Errors: 0. Skipped after source failures: {skipped}.", scenario.not_assessed));
    }
    assert_eq!(stderr.lines().collect::<Vec<_>>(), diagnostics);
    assert_prioritized(scenario, reports, html);
}

fn assert_overview(scenario: &Scenario, summary: &Value, html: &str, stdout: &str) {
    let requested = scenario.tables.len();
    let failed = requested - scenario.loaded;
    let selected = requested * RULES.len();
    let on_loaded = scenario.loaded * RULES.len();
    let findings = scenario.findings.len();
    let completed = scenario.passed + findings;
    let skipped = failed * RULES.len();
    assert_eq!(
        summary["tables"],
        json!({
            "requested": requested.to_string(), "loaded": scenario.loaded.to_string(),
            "failed": failed.to_string(), "loaded_without_selected_checks": "0",
            "with_completed_checks": scenario.loaded.to_string()
        })
    );
    assert_eq!(
        summary["checks"],
        json!({
            "selected": selected.to_string(), "on_loaded_tables": on_loaded.to_string(),
            "completed": completed.to_string(), "passed": scenario.passed.to_string(),
            "with_findings": findings.to_string(), "partial": "0",
            "not_assessed": scenario.not_assessed.to_string(), "errors": "0",
            "skipped_source_failure": skipped.to_string()
        })
    );
    let references: Vec<_> = scenario.findings.iter().map(|&(table, check)| {
        json!({"table_index": table, "check_index": check, "finding_index": 0})
    }).collect();
    assert_eq!(summary["prioritized_findings"], json!(references));

    assert!(stdout.contains(&format!(
        "Tables loaded: {}/{requested}. Checks completed: {completed}/{selected}. Findings: {findings}.",
        scenario.loaded
    )));
    let (_, coverage) = html.split_once(r#"<section id="coverage""#).unwrap();
    let coverage = coverage.split_once("</section>").unwrap().0;
    assert!(coverage.contains(&format!("<strong>{}</strong>", scenario.status)));
    assert!(coverage.contains(&format!(
        "<dt>Tables loaded</dt><dd>{}<span> / {requested} requested</span></dd>",
        scenario.loaded
    )));
    assert!(coverage.contains(&format!(
        "<dt>Checks completed</dt><dd>{completed}<span> / {selected} selected</span></dd>"
    )));
    for (label, value) in [
        ("Prioritized findings", findings),
        ("Failed tables", failed),
        ("Tables with completed checks", scenario.loaded),
        ("Loaded tables with no checks", 0),
        ("Checks on loaded tables", on_loaded),
        ("Passed checks", scenario.passed),
        ("Checks with findings", findings),
        ("Partial checks", 0),
        ("Not assessed", scenario.not_assessed),
        ("Check errors", 0),
        ("Skipped after source failure", skipped),
    ] {
        assert!(
            coverage.contains(&format!("<dt>{label}</dt><dd>{value}</dd>")),
            "{label}"
        );
    }
}

fn assert_prioritized(scenario: &Scenario, tables: &[Value], html: &str) {
    let (_, findings) = html.split_once(r#"<section id="findings""#).unwrap();
    let findings = findings.split_once("</section>").unwrap().0;
    let entries: Vec<_> = findings
        .split(r#"<li><div class="entry-head">"#)
        .skip(1)
        .collect();
    assert_eq!(entries.len(), scenario.findings.len());
    for (entry, &(table, check)) in entries.iter().zip(scenario.findings) {
        let finding = &tables[table]["checks"][check]["findings"][0];
        let link = format!(r##"href="#table-{}-check-{}""##, table + 1, check + 1);
        assert!(
            entry.contains(&link),
            "{} priority or destination",
            scenario.name
        );
        let alias = scenario.tables[table];
        assert!(entry.contains(&format!("<span class=\"muted\">{alias}</span>")));
        assert!(entry.contains(finding["observation"].as_str().unwrap()));
        let recommendation = finding["recommendation"]
            .as_str()
            .unwrap()
            .replace('\'', "&#39;");
        assert!(entry.contains(&recommendation));
    }
}

fn assert_offline(html: &str) {
    assert!(html.starts_with("<!doctype html>"));
    assert!(html.contains("<style>"));
    assert!(html.contains("default-src 'none'"));
    for element in ["<script", "<link", "<iframe", " src="] {
        assert!(!html.contains(element), "{element}");
    }
    let links: Vec<_> = html.split("href=\"").skip(1).collect();
    assert!(!links.is_empty());
    for link in links {
        let target = link.strip_prefix('#').unwrap().split_once('"').unwrap().0;
        assert!(
            html.contains(&format!("id=\"{target}\"")),
            "broken link #{target}"
        );
    }
}
