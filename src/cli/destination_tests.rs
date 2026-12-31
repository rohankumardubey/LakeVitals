use std::{fs, os::unix::fs::symlink};

use lakevitals::config::ScanConfig;
use serde_json::{Value, json};

use super::{Destination, DestinationError};

#[test]
fn publication_revalidates_output_directory_after_scan_preflight() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source");
    let output = root.path().join("reports");
    let alias = root.path().join("alias");
    fs::create_dir(&source).unwrap();
    fs::create_dir(&output).unwrap();
    symlink(&output, &alias).unwrap();
    let config_file = root.path().join("scan.json");
    let mut config: Value =
        serde_json::from_str(include_str!("../../lakevitals.example.json")).unwrap();
    config["tables"][0]["path"] = json!("source");
    fs::write(&config_file, config.to_string()).unwrap();
    let config = ScanConfig::load(&config_file).unwrap();
    let requested = alias.join("report.json");
    let destination =
        Destination::prepare(&requested, &config_file, config.tables(), false).unwrap();

    fs::remove_file(&alias).unwrap();
    symlink(&source, &alias).unwrap();
    assert!(matches!(
        destination.stage("{}").and_then(|staged| staged.publish()),
        Err(DestinationError::Unsafe(_))
    ));
    assert_eq!(fs::read_dir(source).unwrap().count(), 0);
    assert_eq!(fs::read_dir(output).unwrap().count(), 0);
}
