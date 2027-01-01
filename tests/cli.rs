use std::process::Command;

#[path = "cli/scan.rs"]
mod scan;

#[path = "cli/history.rs"]
mod history;
#[path = "cli/html.rs"]
mod html;

#[path = "cli/publication.rs"]
mod publication;

#[path = "cli/redaction.rs"]
mod redaction;

#[path = "cli/support.rs"]
mod support;

#[test]
fn help_describes_the_actual_capability() {
    let output = Command::new(env!("CARGO_BIN_EXE_lakevitals"))
        .arg("--help")
        .output()
        .expect("CLI should launch");
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("help should be UTF-8");
    assert!(stdout.contains("Usage: lakevitals"));
    assert!(stdout.contains("lakevitals scan --config"));
}

#[test]
fn version_matches_the_package() {
    let output = Command::new(env!("CARGO_BIN_EXE_lakevitals"))
        .arg("--version")
        .output()
        .expect("CLI should launch");
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        format!("lakevitals {}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn scan_rejects_positional_input_and_reports_usage() {
    let output = Command::new(env!("CARGO_BIN_EXE_lakevitals"))
        .args(["scan", "./example-table"])
        .output()
        .expect("CLI should launch");
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(!output.stderr.is_empty());
}
