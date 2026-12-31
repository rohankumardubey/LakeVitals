use std::fs;

use serde_json::json;

use super::support::{Fixture, code};

#[test]
fn configured_scan_writes_a_complete_healthy_report() {
    let fixture = Fixture::new();
    let mut config = fixture.config();
    config["rules"]["small_files"]["cutoff_bytes"] = json!(1);
    config["rules"]["recency"]["expected_cadence_millis"] = json!(u64::MAX);
    config["rules"]["recency"]["grace_millis"] = json!(0);
    config["rules"]["partitions"]["tiny_cutoff_bytes"] = json!(1);
    config["rules"]["partitions"]["imbalance_basis"] = json!("files");
    fixture.write_config(&config);

    let output = fixture.scan(&[]);
    code(&output, 0);
    assert!(output.stderr.is_empty());
    assert!(String::from_utf8_lossy(&output.stdout).contains("Checks completed: 3/3"));
    let report = fixture.report("reports/result.json");
    assert_eq!(report["schema_version"], 1);
    assert_eq!(report["summary"]["checks"]["passed"], "3");
    assert_eq!(report["summary"]["prioritized_findings"], json!([]));
    let table = &report["tables"][0];
    assert_eq!(table["identity"]["source_id"], "local-delta");
    assert_eq!(table["identity"]["table_id"], "demo");
    assert_eq!(table["snapshot"]["revision"], "1");
    assert_eq!(
        table["snapshot"]["adapter_version"],
        concat!(env!("CARGO_PKG_VERSION"), "+kernel.0.30.1")
    );
    assert_eq!(
        table["snapshot"]["collected_at_utc_ms"],
        report["assessed_at_utc_ms"]
    );
    assert!(!fixture.path("reports/result.html").exists());
    fixture.assert_table_unchanged();
}

#[test]
fn findings_produce_exit_one_and_cli_output_overrides_the_config_relative_to_working_directory() {
    let fixture = Fixture::new();
    fixture.write_config(&fixture.config());
    let output = fixture.scan(&["--output", "reports/override.json"]);
    code(&output, 1);
    assert!(!fixture.path("reports/result.json").exists());
    let report = fixture.report("reports/override.json");
    assert_eq!(report["summary"]["checks"]["with_findings"], "3");
    assert_eq!(
        report["summary"]["prioritized_findings"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("Findings: 4."));
    fixture.assert_table_unchanged();
}

#[test]
fn mixed_source_failures_keep_request_order_and_successful_results_with_sanitized_diagnostics() {
    let fixture = Fixture::new();
    let secret = "private-path-fixture";
    fixture.unsupported(secret);
    fs::create_dir(fixture.path("not-delta")).unwrap();
    let mut config = fixture.config();
    config["tables"].as_array_mut().unwrap().extend([
        json!({"id":"missing", "source":"local_delta", "path":"../not-there"}),
        json!({"id":"unsupported", "source":"local_delta", "path": format!("../{secret}")}),
        json!({"id":"invalid", "source":"local_delta", "path":"../not-delta"}),
    ]);
    fixture.write_config(&config);
    let output = fixture.scan(&[]);
    code(&output, 3);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Table 2 (missing): The source table could not be found."));
    assert!(
        stderr.contains("Table 3 (unsupported): The source uses an unsupported table feature.")
    );
    assert!(stderr.contains("Table 4 (invalid): The source metadata is invalid or incomplete."));
    assert!(stderr.contains("Skipped after source failures: 9."));
    assert!(!stderr.contains(secret));
    assert!(!fixture.path("not-there").exists());

    let report = fixture.report("reports/result.json");
    assert!(!report.to_string().contains(secret));
    assert_eq!(report["summary"]["tables"]["loaded"], "1");
    assert_eq!(report["summary"]["tables"]["failed"], "3");
    assert_eq!(report["summary"]["checks"]["selected"], "12");
    assert_eq!(report["summary"]["checks"]["completed"], "3");
    assert_eq!(
        report["summary"]["prioritized_findings"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    assert_eq!(report["tables"][0]["status"], "loaded");
    for (index, id, reason) in [
        (1, "missing", "not_found"),
        (2, "unsupported", "unsupported_feature"),
        (3, "invalid", "invalid_table"),
    ] {
        let table = &report["tables"][index];
        assert_eq!(table["status"], "source_failed");
        assert_eq!(table["identity"]["table_id"], id);
        assert_eq!(table["error"], reason);
        assert_eq!(table["skipped_checks"].as_array().unwrap().len(), 3);
        assert!(table.get("snapshot").is_none());
    }
    fixture.assert_table_unchanged();
}

#[test]
fn incomplete_rule_outcome_produces_a_report_even_when_all_tables_load() {
    let fixture = Fixture::new();
    let log_file = fixture.path("table/_delta_log/00000000000000000001.json");
    let original = fs::read_to_string(&log_file).unwrap();
    let mut contents = original
        .lines()
        .filter(|line| !line.contains("\"commitInfo\""))
        .collect::<Vec<_>>()
        .join("\n");
    contents.push('\n');
    fs::write(&log_file, &contents).unwrap();
    fixture.write_config(&fixture.config());
    let output = fixture.scan(&[]);
    code(&output, 3);
    assert!(String::from_utf8_lossy(&output.stderr).contains("Not assessed: 1."));
    let report = fixture.report("reports/result.json");
    assert_eq!(report["summary"]["tables"]["loaded"], "1");
    assert_eq!(report["summary"]["checks"]["not_assessed"], "1");
    assert_eq!(
        report["tables"][0]["checks"][1]["outcome"]["status"],
        "not_assessed"
    );
    assert_eq!(fs::read_to_string(&log_file).unwrap(), contents);
}

#[test]
fn scan_help_and_invalid_config_have_no_output_side_effects() {
    let fixture = Fixture::new();
    let help = fixture.command(&["scan", "--help"]);
    code(&help, 0);
    assert!(String::from_utf8_lossy(&help.stdout).contains("--overwrite"));
    code(
        &fixture.command(&["scan", "--config", "--output", "ignored"]),
        2,
    );
    code(&fixture.command(&["unknown-private-command"]), 2);
    code(&fixture.scan(&["--private-argument"]), 2);

    let absent = fixture.scan(&[]);
    code(&absent, 2);
    assert!(!String::from_utf8_lossy(&absent.stderr).contains("config/scan.json"));
    let mut config = fixture.config();
    config["rules"]["recency"]["unrecognized_secret"] = json!("synthetic-secret");
    fixture.write_config(&config);
    let invalid = fixture.scan(&[]);
    code(&invalid, 2);
    let stderr = String::from_utf8_lossy(&invalid.stderr);
    assert!(stderr.contains("configuration"));
    assert!(!stderr.contains("synthetic-secret"));
    assert!(!stderr.contains("unrecognized_secret"));
    let mut config = fixture.config();
    config.as_object_mut().unwrap().remove("output");
    fixture.write_config(&config);
    let no_destination = fixture.scan(&[]);
    code(&no_destination, 2);
    assert!(String::from_utf8_lossy(&no_destination.stderr).contains("Set output.json"));
    assert!(!fixture.path("reports/result.json").exists());
    fixture.assert_table_unchanged();
}
