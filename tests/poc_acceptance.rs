use std::{fs, process::Command};

use serde_json::{Value, json};

#[path = "poc/checks.rs"]
mod checks;
#[path = "support/delta.rs"]
mod delta;
#[path = "poc/expected.rs"]
mod expected;
#[path = "poc/fixtures.rs"]
mod fixtures;
#[path = "poc/report.rs"]
mod report;

#[test]
fn configured_poc_matches_independently_specified_assessments() {
    let workspace = tempfile::Builder::new()
        .prefix("lakevitals-poc-")
        .tempdir()
        .unwrap();
    let root = workspace.path();
    let source = root.join("tables");
    let timestamps = fixtures::create_tables(&source);
    let original = fixtures::tree(&source);

    for scenario in expected::SCENARIOS {
        let run = root.join(scenario.name);
        fs::create_dir(&run).unwrap();
        let tables: Vec<_> = scenario
            .tables
            .iter()
            .map(
                |&id| json!({"id": id, "source": "local_delta", "path": format!("../tables/{id}")}),
            )
            .collect();
        let mut config: Value =
            serde_json::from_str(include_str!("fixtures/poc/policies.json")).unwrap();
        config["tables"] = json!(tables);
        fs::write(run.join("scan.json"), config.to_string()).unwrap();

        let output = Command::new(env!("CARGO_BIN_EXE_lakevitals"))
            .current_dir(root)
            .args(["scan", "--config"])
            .arg(run.join("scan.json"))
            .args(["--format", "both"])
            .output()
            .unwrap();
        let stdout = std::str::from_utf8(&output.stdout).unwrap();
        let stderr = std::str::from_utf8(&output.stderr).unwrap();
        assert_eq!(
            output.status.code(),
            Some(scenario.exit),
            "{}\n{stdout}{stderr}",
            scenario.name
        );
        let json = fs::read_to_string(run.join("report.json")).unwrap();
        let html = fs::read_to_string(run.join("report.html")).unwrap();
        report::verify(scenario, timestamps, &json, &html, stdout, stderr);
        assert_eq!(
            fixtures::tree(&source),
            original,
            "{} modified a source",
            scenario.name
        );
        println!(
            "{} (exit {})\n{stdout}{stderr}",
            scenario.name, scenario.exit
        );
    }

    if std::env::var("LAKEVITALS_KEEP_POC").as_deref() == Ok("1") {
        println!(
            "Synthetic tables, configs and reports: {}",
            workspace.keep().display()
        );
    }
}
