mod support;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use lakevitals::model::{
    DataType, Metadata, NormalizedSnapshot, ScanErrorKind, TableFormat, UnavailableReason,
    UnixMillis,
};
use lakevitals::sources::delta::LocalDeltaReader;
use serde_json::json;

use support::delta::{DeltaFixture, add};

fn read(fixture: &DeltaFixture) -> NormalizedSnapshot {
    LocalDeltaReader::new()
        .read_snapshot(fixture.path(), UnixMillis(5_000))
        .unwrap()
}

#[test]
fn inventories_active_log_entries_without_reading_data_files_or_writing_metadata() {
    let fixture = DeltaFixture::new(&[]);
    fixture.write_commit(
        1,
        &[
            add("large.parquet", 1_048_576, json!({}), Some(10_000)),
            add("tiny.parquet", 16, json!({}), Some(1)),
            json!({"commitInfo": {"timestamp": 200}}),
        ],
    );
    fs::write(fixture.path().join("untracked.parquet"), "not active").unwrap();
    let before = directory_contents(fixture.path());
    let snapshot = read(&fixture);
    assert_eq!(snapshot.identity.table.id, "synthetic-table-id");
    assert_eq!(snapshot.identity.table.format, TableFormat::Delta);
    assert_eq!(snapshot.identity.revision, "1");
    assert_eq!(snapshot.identity.collected_at, UnixMillis(5_000));
    let files = snapshot.metadata.active_files.complete_value().unwrap();
    assert_eq!(
        files
            .iter()
            .map(|file| file.path.as_str())
            .collect::<Vec<_>>(),
        ["large.parquet", "tiny.parquet"]
    );
    assert_eq!(files[0].size_bytes.complete_value(), Some(&1_048_576));
    assert_eq!(
        files[0].physical_record_count.complete_value(),
        Some(&10_000)
    );
    assert_eq!(files[1].size_bytes.complete_value(), Some(&16));
    assert!(!fixture.path().join("large.parquet").exists());
    let commit = snapshot.metadata.last_commit.complete_value().unwrap();
    assert_eq!(commit.timestamp, UnixMillis(200));
    assert!(
        commit
            .provenance
            .ends_with("00000000000000000001.json:commitInfo.timestamp")
    );
    assert_eq!(directory_contents(fixture.path()), before);
}

#[test]
fn replays_removals_readditions_and_unordered_commit_actions() {
    let fixture = DeltaFixture::new(&[]);
    fixture.write_commit(
        1,
        &[
            add("old.parquet", 10, json!({}), Some(1)),
            add("retained.parquet", 20, json!({}), Some(2)),
        ],
    );
    fixture.write_commit(2, &[
        json!({"remove": {"path": "old.parquet", "deletionTimestamp": 200, "dataChange": true}}),
        add("new.parquet", 30, json!({}), Some(3)),
    ]);
    let snapshot = read(&fixture);
    let files = snapshot.metadata.active_files.complete_value().unwrap();
    assert_eq!(
        files
            .iter()
            .map(|file| file.path.as_str())
            .collect::<Vec<_>>(),
        ["new.parquet", "retained.parquet"]
    );
    fixture.write_commit(3, &[add("old.parquet", 40, json!({}), Some(4))]);
    assert_eq!(
        read(&fixture)
            .metadata
            .active_files
            .complete_value()
            .unwrap()
            .len(),
        3
    );
    // The earlier returned snapshot is a fixed revision, not a live view.
    assert_eq!(snapshot.identity.revision, "2");
    assert_eq!(files.len(), 2);
}

#[test]
fn reads_classic_checkpoint_and_tail_after_original_json_is_removed() {
    let fixture = DeltaFixture::new(&[]);
    fixture.write_commit(1, &[add("old.parquet", 10, json!({}), Some(1))]);
    fixture.checkpoint();
    fs::remove_file(fixture.path().join("_delta_log/00000000000000000000.json")).unwrap();
    fs::remove_file(fixture.path().join("_delta_log/00000000000000000001.json")).unwrap();
    let checkpoint_snapshot = read(&fixture);
    assert_eq!(checkpoint_snapshot.identity.revision, "1");
    assert_eq!(
        checkpoint_snapshot
            .metadata
            .active_files
            .complete_value()
            .unwrap()
            .len(),
        1
    );
    assert!(
        matches!(checkpoint_snapshot.metadata.last_commit, Metadata::Unavailable(ref missing) if missing.reason == UnavailableReason::Missing)
    );
    fixture.write_commit(2, &[
        json!({"remove": {"path": "old.parquet", "deletionTimestamp": 200, "dataChange": true}}),
        add("new.parquet", 30, json!({}), Some(3)),
    ]);
    let snapshot = read(&fixture);
    assert_eq!(snapshot.identity.revision, "2");
    let files = snapshot.metadata.active_files.complete_value().unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].path, "new.parquet");
    assert_eq!(files[0].physical_record_count.complete_value(), Some(&3));
}

#[test]
fn preserves_null_partition_values_through_json_and_checkpoint_reads() {
    let fixture = DeltaFixture::new(&["region"]);
    fixture.write_commit(
        1,
        &[
            add(
                "region=null/part.parquet",
                4,
                json!({"region": null}),
                Some(0),
            ),
            add("region=IN/part.parquet", 8, json!({"region": "IN"}), None),
        ],
    );
    for checkpoint in [false, true] {
        if checkpoint {
            fixture.checkpoint();
        }
        let snapshot = read(&fixture);
        assert_eq!(
            snapshot
                .metadata
                .partition_columns
                .complete_value()
                .unwrap(),
            &["region"]
        );
        let files = snapshot.metadata.active_files.complete_value().unwrap();
        let null_file = files
            .iter()
            .find(|file| file.path.contains("null/"))
            .unwrap();
        assert_eq!(
            null_file
                .partition_values
                .complete_value()
                .unwrap()
                .get("region"),
            Some(&None)
        );
        assert_eq!(null_file.physical_record_count.complete_value(), Some(&0));
        let missing_stats = files.iter().find(|file| file.path.contains("IN/")).unwrap();
        assert_eq!(
            missing_stats
                .partition_values
                .complete_value()
                .unwrap()
                .get("region"),
            Some(&Some("IN".into()))
        );
        assert!(
            matches!(missing_stats.physical_record_count, Metadata::Unavailable(ref missing) if missing.reason == UnavailableReason::Missing)
        );
    }
}

#[test]
fn missing_partition_keys_are_not_invented_as_sql_nulls() {
    let fixture = DeltaFixture::new(&["region"]);
    fixture.write_commit(1, &[add("part.parquet", 1, json!({}), None)]);
    let error = LocalDeltaReader::new()
        .read_snapshot(fixture.path(), UnixMillis(0))
        .unwrap_err();
    assert_eq!(error.kind, ScanErrorKind::InvalidTable);
}

#[test]
fn baseline_writer_version_one_is_supported() {
    let fixture = DeltaFixture::with_writer_version(&[], 1);
    fixture.write_commit(1, &[add("part.parquet", 1, json!({}), Some(1))]);
    let snapshot = read(&fixture);
    assert_eq!(
        snapshot
            .metadata
            .active_files
            .complete_value()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn empty_table_has_complete_empty_inventory_and_normalized_nested_schema() {
    let fixture = DeltaFixture::new(&[]);
    let snapshot = read(&fixture);
    assert!(
        snapshot
            .metadata
            .active_files
            .complete_value()
            .unwrap()
            .is_empty()
    );
    assert!(
        snapshot
            .metadata
            .partition_columns
            .complete_value()
            .unwrap()
            .is_empty()
    );
    let schema = snapshot.metadata.schema.complete_value().unwrap();
    assert_eq!(schema[0].data_type, DataType::Int64);
    assert!(!schema[0].nullable);
    assert!(!schema[2].nullable);
    let DataType::List {
        element,
        element_nullable,
    } = &schema[2].data_type
    else {
        panic!("expected a list")
    };
    assert!(*element_nullable);
    let DataType::Struct(fields) = element.as_ref() else {
        panic!("expected nested fields")
    };
    assert_eq!(
        fields[0].data_type,
        DataType::Decimal {
            precision: 18,
            scale: 2
        }
    );
    assert!(!fields[0].nullable);
    assert_eq!(
        fields[1].data_type,
        DataType::Map {
            key: Box::new(DataType::Utf8),
            value: Box::new(DataType::Utf8),
            value_nullable: true
        }
    );
    assert_eq!(
        schema[3].data_type,
        DataType::Timestamp {
            timezone: Some("UTC".into())
        }
    );
}

#[test]
fn commit_timestamp_never_uses_an_older_commit_or_file_mtime() {
    let fixture = DeltaFixture::new(&[]);
    fixture.write_commit(1, &[add("part.parquet", 1, json!({}), None)]);
    assert!(
        matches!(read(&fixture).metadata.last_commit, Metadata::Unavailable(ref missing) if missing.reason == UnavailableReason::Missing)
    );
    fixture.write_commit(2, &[json!({"commitInfo": {"timestamp": "invalid"}})]);
    assert!(
        read(&fixture)
            .metadata
            .last_commit
            .complete_value()
            .is_none()
    );
}

#[test]
fn non_table_missing_corrupt_and_unsupported_sources_have_distinct_errors() {
    let empty_directory = tempfile::tempdir().unwrap();
    let reader = LocalDeltaReader::new();
    assert_eq!(
        reader
            .read_snapshot(&empty_directory.path().join("missing"), UnixMillis(0))
            .unwrap_err()
            .kind,
        ScanErrorKind::NotFound
    );
    assert!(!empty_directory.path().join("missing").exists());
    assert_eq!(
        reader
            .read_snapshot(empty_directory.path(), UnixMillis(0))
            .unwrap_err()
            .kind,
        ScanErrorKind::InvalidTable
    );
    let corrupt = DeltaFixture::new(&[]);
    fs::write(
        corrupt.path().join("_delta_log/00000000000000000001.json"),
        "not JSON\n",
    )
    .unwrap();
    assert_eq!(
        reader
            .read_snapshot(corrupt.path(), UnixMillis(0))
            .unwrap_err()
            .kind,
        ScanErrorKind::InvalidTable
    );
    let unsupported = DeltaFixture::new(&[]);
    unsupported.write_commit(1, &[json!({"protocol": {"minReaderVersion": 3, "minWriterVersion": 7, "readerFeatures": ["notSupportedByAnyReader"], "writerFeatures": ["notSupportedByAnyReader"]}})]);
    assert_eq!(
        reader
            .read_snapshot(unsupported.path(), UnixMillis(0))
            .unwrap_err()
            .kind,
        ScanErrorKind::UnsupportedFeature
    );
    let writer_feature = DeltaFixture::new(&[]);
    writer_feature.write_commit(1, &[json!({"protocol": {"minReaderVersion": 1, "minWriterVersion": 7, "writerFeatures": ["appendOnly"]}})]);
    assert_eq!(
        reader
            .read_snapshot(writer_feature.path(), UnixMillis(0))
            .unwrap_err()
            .kind,
        ScanErrorKind::UnsupportedFeature
    );
}

#[test]
fn negative_file_size_and_incomplete_log_history_cannot_yield_an_inventory() {
    let invalid_size = DeltaFixture::new(&[]);
    invalid_size.write_commit(1, &[add("bad.parquet", -1, json!({}), None)]);
    assert_eq!(
        LocalDeltaReader::new()
            .read_snapshot(invalid_size.path(), UnixMillis(0))
            .unwrap_err()
            .kind,
        ScanErrorKind::InvalidTable
    );
    let missing_history = DeltaFixture::new(&[]);
    missing_history.write_commit(2, &[add("part.parquet", 1, json!({}), None)]);
    assert_eq!(
        LocalDeltaReader::new()
            .read_snapshot(missing_history.path(), UnixMillis(0))
            .unwrap_err()
            .kind,
        ScanErrorKind::InvalidTable
    );
}

#[cfg(unix)]
#[test]
fn unreadable_log_directory_is_reported_as_access_denied() {
    use std::os::unix::fs::PermissionsExt;
    let fixture = DeltaFixture::new(&[]);
    let log = fixture.path().join("_delta_log");
    let original = fs::metadata(&log).unwrap().permissions();
    fs::set_permissions(&log, fs::Permissions::from_mode(0o000)).unwrap();
    let enforced = fs::read_dir(&log).is_err();
    let result = LocalDeltaReader::new().read_snapshot(fixture.path(), UnixMillis(0));
    fs::set_permissions(log, original).unwrap();
    if enforced {
        assert_eq!(result.unwrap_err().kind, ScanErrorKind::AccessDenied);
    } else {
        eprintln!(
            "Permission fixture not enforced by this privileged filesystem; typed permission mapping is unit-tested"
        );
    }
}

fn directory_contents(path: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    for entry in fs::read_dir(path).unwrap() {
        let entry = entry.unwrap();
        if entry.path().is_dir() {
            for (relative, bytes) in directory_contents(&entry.path()) {
                files.insert(
                    format!("{}/{relative}", entry.file_name().to_string_lossy()),
                    bytes,
                );
            }
        } else {
            files.insert(
                entry.file_name().to_string_lossy().into(),
                fs::read(entry.path()).unwrap(),
            );
        }
    }
    files
}
