use std::fs;

use serde_json::{Value, json};

use super::support::{Fixture, code, names};

#[test]
fn scan_persists_named_reports_and_compare_prints_changes_from_explicit_runs() {
    let fixture = Fixture::new();
    fs::create_dir(fixture.path("history")).unwrap();
    fixture.write_config(&fixture.config());
    let baseline = fixture.scan(&[
        "--format",
        "both",
        "--history-dir",
        "history",
        "--run-id",
        "before",
        "--source-id",
        "local-demo",
    ]);
    code(&baseline, 1);
    assert!(String::from_utf8_lossy(&baseline.stdout).contains("History run saved."));
    let entry_path = fixture.path("history/run-before.json");
    let baseline = fs::read(&entry_path).unwrap();
    let entry: Value = serde_json::from_slice(&baseline).unwrap();
    assert_eq!(entry["report"], fixture.report("reports/result.json"));
    assert_eq!(
        entry["report"]["tables"][0]["identity"]["source_id"],
        "local-demo"
    );

    let repeated = fixture.scan(&[
        "--overwrite",
        "--history-dir",
        "history",
        "--run-id",
        "before",
        "--source-id",
        "local-demo",
    ]);
    code(&repeated, 4);
    assert!(String::from_utf8_lossy(&repeated.stderr).contains("history run already exists"));
    assert_eq!(fs::read(&entry_path).unwrap(), baseline);

    let tail = fixture.path("table/_delta_log/00000000000000000002.json");
    let remove = json!({"remove": {"path": "region=null/small.parquet", "deletionTimestamp": 300, "dataChange": true}});
    let file = json!({"add": {"path": "region=null/large.parquet", "partitionValues": {"region": null},
        "size": 1048576, "modificationTime": 300, "dataChange": true}});
    let commit = json!({"commitInfo": {"timestamp": 300}});
    let tail_bytes = format!("{remove}\n{file}\n{commit}\n");
    fs::write(&tail, &tail_bytes).unwrap();
    let current = fixture.scan(&[
        "--format",
        "html",
        "--overwrite",
        "--history-dir",
        "history",
        "--run-id",
        "after",
        "--source-id",
        "local-demo",
    ]);
    code(&current, 1);
    let result = compare(&fixture, "after");
    code(&result, 0);
    let stdout = std::str::from_utf8(&result.stdout).unwrap();
    assert!(stdout.contains("local-demo / demo (Delta)"));
    assert!(stdout.contains("Revision 1 -> 2"));
    assert!(stdout.contains("layout.small-files: Resolved."));
    assert_eq!(fs::read_to_string(&tail).unwrap(), tail_bytes);
    assert_eq!(
        names(&fixture.path("history")),
        ["run-after.json", "run-before.json"]
    );

    let missing = compare(&fixture, "missing");
    code(&missing, 2);
    assert!(
        String::from_utf8_lossy(&missing.stderr)
            .contains("Current run. The requested history run does not exist.")
    );
    fs::write(fixture.path("history/run-corrupt.json"), "{").unwrap();
    code(&compare(&fixture, "corrupt"), 2);
    fs::remove_file(tail).unwrap();
    fixture.assert_table_unchanged();
}

#[test]
fn incomplete_runs_stay_in_history_and_report_the_blocked_comparison() {
    let fixture = Fixture::new();
    fs::create_dir(fixture.path("history")).unwrap();
    fixture.write_config(&fixture.config());
    code(
        &fixture.scan(&[
            "--history-dir",
            "history",
            "--run-id",
            "before",
            "--source-id",
            "source",
        ]),
        1,
    );
    let mut config = fixture.config();
    config["tables"][0]["path"] = json!("../missing-table");
    fixture.write_config(&config);
    code(
        &fixture.scan(&[
            "--overwrite",
            "--history-dir",
            "history",
            "--run-id",
            "incomplete",
            "--source-id",
            "source",
        ]),
        3,
    );
    let output = compare(&fixture, "incomplete");
    code(&output, 3);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Not comparable. Current run failed to load the table."));
    assert!(!stdout.contains("Resolved"));
}

#[test]
fn history_requires_explicit_scope_and_protects_reports_and_source_paths() {
    let fixture = Fixture::new();
    fixture.write_config(&fixture.config());
    fs::create_dir(fixture.path("history")).unwrap();
    code(&fixture.scan(&["--history-dir", "history"]), 2);
    for directory in ["table", "table/_delta_log"] {
        code(
            &fixture.scan(&[
                "--history-dir",
                directory,
                "--run-id",
                "before",
                "--source-id",
                "local",
            ]),
            2,
        );
    }
    code(
        &fixture.scan(&[
            "--output",
            "history/report.json",
            "--history-dir",
            "history",
            "--run-id",
            "before",
            "--source-id",
            "local",
        ]),
        2,
    );
    assert!(names(&fixture.path("history")).is_empty());
    assert!(names(&fixture.path("reports")).is_empty());
    fixture.assert_table_unchanged();
}

fn compare(fixture: &Fixture, current: &str) -> std::process::Output {
    fixture.command(&[
        "compare",
        "--history-dir",
        "history",
        "--baseline",
        "before",
        "--current",
        current,
    ])
}
