use std::fs;

use serde_json::json;

use super::support::{Fixture, code, names};

#[test]
fn html_selection_uses_its_config_path_with_the_same_finding_exit_code() {
    let fixture = Fixture::new();
    fixture.write_config(&fixture.config());
    code(&fixture.scan(&["--format", "html"]), 1);
    assert!(!fixture.path("reports/result.json").exists());
    let html = fs::read_to_string(fixture.path("reports/result.html")).unwrap();
    assert!(html.starts_with("<!doctype html>"));
    assert!(html.contains("lakevitals-synthetic-demo"));
    assert!(html.contains("4</dd></div></dl>"));
    fixture.assert_table_unchanged();
}

#[test]
fn both_formats_share_assessment_time_coverage_and_partial_results() {
    let fixture = Fixture::new();
    let mut config = fixture.config();
    config["tables"].as_array_mut().unwrap().push(json!({
        "id": "missing", "source": "local_delta", "path": "../missing",
    }));
    fixture.write_config(&config);
    let output = fixture.scan(&["--format", "both"]);
    code(&output, 3);
    let json = fixture.report("reports/result.json");
    let html = fs::read_to_string(fixture.path("reports/result.html")).unwrap();
    let time = json["assessed_at_utc_ms"].as_str().unwrap();
    assert!(html.contains(&format!("<code>{time}</code> ms since Unix epoch")));
    assert!(html.contains("1<span> / 2 requested</span>"));
    assert!(html.contains("3<span> / 6 selected</span>"));
    assert!(html.contains("Source failed"));
    assert!(html.contains("Checks skipped after source failure"));
    assert!(html.contains("Incomplete assessment"));
    assert_eq!(
        names(&fixture.path("reports")),
        ["result.html", "result.json"]
    );
    fixture.assert_table_unchanged();
}

#[test]
fn validates_format_output_paths_and_staging_before_publication() {
    let fixture = Fixture::new();
    let mut config = fixture.config();
    fixture.write_config(&config);
    for args in [
        vec!["--format", "unrecognized"],
        vec!["--format", "both", "--output", "reports/ambiguous"],
        vec![
            "--format",
            "html",
            "--output",
            "table/_delta_log/review.html",
        ],
    ] {
        code(&fixture.scan(&args), 2);
    }
    let existing = fixture.path("reports/result.html");
    fs::write(&existing, "existing file").unwrap();
    code(&fixture.scan(&["--format", "both"]), 4);
    assert_eq!(fs::read_to_string(&existing).unwrap(), "existing file");
    assert!(!fixture.path("reports/result.json").exists());

    config["output"]["html"] = json!("../no-report-dir/unwritable.html");
    fixture.write_config(&config);
    code(&fixture.scan(&["--format", "both"]), 4);
    assert!(!fixture.path("reports/result.json").exists());
    assert!(!fixture.path("no-report-dir").exists());
    assert_eq!(names(&fixture.path("reports")), ["result.html"]);
    fixture.assert_table_unchanged();
}

#[cfg(unix)]
#[test]
fn both_formats_reject_destinations_resolving_to_the_same_path() {
    use std::os::unix::fs::symlink;

    let fixture = Fixture::new();
    symlink(fixture.path("reports"), fixture.path("alias")).unwrap();
    let mut config = fixture.config();
    config["output"]["html"] = json!("../alias/result.json");
    fixture.write_config(&config);
    let output = fixture.scan(&["--format", "both", "--overwrite"]);
    code(&output, 2);
    assert!(String::from_utf8_lossy(&output.stderr).contains("distinct report destinations"));
    assert!(names(&fixture.path("reports")).is_empty());
}
