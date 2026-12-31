use std::fs;

use serde_json::json;

use super::support::{Fixture, code, names};

#[test]
fn refuses_to_clobber_existing_files_and_replaces_them_only_on_request() {
    let fixture = Fixture::new();
    fixture.write_config(&fixture.config());
    let destination = fixture.path("reports/result.json");
    let earlier = b"existing bytes";
    fs::write(&destination, earlier).unwrap();

    let output = fixture.scan(&[]);
    code(&output, 4);
    assert!(String::from_utf8_lossy(&output.stderr).contains("use --overwrite"));
    assert_eq!(fs::read(&destination).unwrap(), earlier);
    assert_eq!(names(&fixture.path("reports")), ["result.json"]);

    let output = fixture.scan(&["--overwrite"]);
    code(&output, 1);
    assert_eq!(fixture.report("reports/result.json")["schema_version"], 1);
    assert_eq!(names(&fixture.path("reports")), ["result.json"]);
    fixture.assert_table_unchanged();
}

#[test]
fn reports_broken_destinations_without_creating_directories_or_echoing_paths() {
    let fixture = Fixture::new();
    fixture.write_config(&fixture.config());
    let fail = fixture.scan(&["--output", "private-missing-parent/result.json"]);
    code(&fail, 4);
    let stderr = String::from_utf8_lossy(&fail.stderr);
    assert!(stderr.contains("resolve the report directory"));
    assert!(!stderr.contains("private-missing-parent"));
    assert!(!fixture.path("private-missing-parent").exists());
    fs::write(fixture.path("reports/file-parent"), "do not replace").unwrap();
    code(
        &fixture.scan(&["--output", "reports/file-parent/result.json"]),
        4,
    );
    assert_eq!(names(&fixture.path("reports")), ["file-parent"]);
    assert_eq!(
        fs::read_to_string(fixture.path("reports/file-parent")).unwrap(),
        "do not replace"
    );
    code(&fixture.scan(&["--output", "reports/"]), 2);
    fixture.assert_table_unchanged();
}

#[cfg(unix)]
#[test]
fn an_unwritable_parent_does_not_publish_or_leave_staged_files() {
    use std::{io::ErrorKind, os::unix::fs::PermissionsExt};

    let fixture = Fixture::new();
    fixture.write_config(&fixture.config());
    let reports = fixture.path("reports");
    let original = fs::metadata(&reports).unwrap().permissions();
    fs::set_permissions(&reports, fs::Permissions::from_mode(0o500)).unwrap();
    // Processes with elevated permissions can still write this directory.
    let probe_path = reports.join("probe");
    let probe = fs::File::create(&probe_path);
    let output = match probe {
        Ok(_) => None,
        Err(error) if error.kind() == ErrorKind::PermissionDenied => Some(fixture.scan(&[])),
        Err(error) => panic!("unexpected permission probe error: {error}"),
    };
    fs::set_permissions(&reports, original).unwrap();
    if let Some(output) = output {
        code(&output, 4);
        assert!(String::from_utf8_lossy(&output.stderr).contains("stage the JSON report"));
        assert!(names(&reports).is_empty());
        fixture.assert_table_unchanged();
    } else {
        fs::remove_file(probe_path).unwrap();
    }
}

#[test]
fn rejects_outputs_under_selected_and_unselected_delta_tables_and_over_the_config() {
    let fixture = Fixture::new();
    fixture.add_table("other-table");
    fixture.write_config(&fixture.config());
    let input_config = fs::read(fixture.path("config/scan.json")).unwrap();
    for path in [
        "table/r.json",
        "table/_delta_log/r.json",
        "other-table/r.json",
        "config/scan.json",
    ] {
        code(&fixture.scan(&["--output", path, "--overwrite"]), 2);
    }
    assert_eq!(names(&fixture.path("other-table")), ["_delta_log"]);
    assert_eq!(
        fs::read(fixture.path("config/scan.json")).unwrap(),
        input_config
    );
    assert!(names(&fixture.path("reports")).is_empty());
    fixture.assert_table_unchanged();
}

#[cfg(unix)]
#[test]
fn rejects_symlink_aliases_into_sources_and_duplicate_source_paths() {
    use std::os::unix::fs::symlink;

    let fixture = Fixture::new();
    let mut config = fixture.config();
    fixture.write_config(&config);
    symlink(fixture.path("table/_delta_log"), fixture.path("log-alias")).unwrap();
    code(
        &fixture.scan(&["--output", "log-alias/result.json", "--overwrite"]),
        2,
    );
    symlink(
        fixture.path("table/_delta_log/00000000000000000000.json"),
        fixture.path("reports/linked.json"),
    )
    .unwrap();
    code(
        &fixture.scan(&["--output", "reports/linked.json", "--overwrite"]),
        2,
    );
    assert!(
        fs::symlink_metadata(fixture.path("reports/linked.json"))
            .unwrap()
            .is_symlink()
    );
    symlink(fixture.path("table"), fixture.path("table-alias")).unwrap();
    config["tables"].as_array_mut().unwrap().push(json!({
        "id":"alias", "source":"local_delta", "path":"../table-alias",
    }));
    fixture.write_config(&config);
    let duplicate = fixture.scan(&[]);
    code(&duplicate, 2);
    assert!(String::from_utf8_lossy(&duplicate.stderr).contains("same local source"));
    assert!(!fixture.path("reports/result.json").exists());
    fixture.assert_table_unchanged();
}

#[cfg(unix)]
#[test]
fn protects_a_selected_tables_log_when_the_log_is_itself_a_symlink() {
    use std::os::unix::fs::symlink;

    let fixture = Fixture::new();
    let log = fixture.path("table/_delta_log");
    let detached = fixture.path("external-log");
    fs::rename(&log, &detached).unwrap();
    symlink(&detached, &log).unwrap();
    fixture.write_config(&fixture.config());
    let before = names(&detached);
    code(
        &fixture.scan(&["--output", "external-log/report.json", "--overwrite"]),
        2,
    );
    assert_eq!(names(&detached), before);
}
