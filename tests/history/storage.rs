use std::{fs, sync::Barrier};

use lakevitals::{
    history::{HISTORY_VERSION, HistoryError, HistoryStore, RunId, ScopeError},
    model::{DataType, Metadata, SchemaField},
};
use serde_json::{Value, json};

use super::{
    diagnostic_snapshots::snapshot,
    support::{report, small_files},
};

#[test]
fn history_round_trips_the_report_including_schema_revision_and_coverage() {
    let mut snapshot = snapshot("orders", &[128, 4096], 100);
    snapshot.metadata.schema = Metadata::Complete(vec![SchemaField {
        name: "order_id".into(),
        nullable: false,
        data_type: DataType::Int64,
    }]);
    snapshot.identity.table.location = Some("private-fixture-location".into());
    let report = report(&small_files(), &[snapshot], 200, "source");
    let root = tempfile::tempdir().unwrap();
    let id = RunId::new("monday").unwrap();
    let store = HistoryStore::open(root.path()).unwrap();

    let run = store.prepare(id.clone(), &[]).unwrap();
    run.stage(&report).unwrap().publish().unwrap();
    let loaded = HistoryStore::open(root.path()).unwrap().load(&id).unwrap();
    assert_eq!(loaded.id, id);
    assert_eq!(loaded.report, report);
    let contents = fs::read_to_string(root.path().join("run-monday.json")).unwrap();
    assert!(!contents.contains("private-fixture-location"));
    let entry: Value = serde_json::from_str(&contents).unwrap();
    assert_eq!(entry["history_version"], HISTORY_VERSION);
    assert_eq!(entry["report"]["assessed_at_utc_ms"], "200");
    assert_eq!(entry["report"]["tables"][0]["snapshot"]["revision"], "7");
    assert_eq!(
        entry["report"]["tables"][0]["schema"]["value"][0]["name"],
        "order_id"
    );
}

#[test]
fn dropped_writes_stay_invisible_and_concurrent_publication_cannot_replace_a_run() {
    let baseline = report(
        &small_files(),
        &[snapshot("orders", &[128, 4096], 100)],
        200,
        "source",
    );
    let current = report(
        &small_files(),
        &[snapshot("orders", &[128, 4096], 100)],
        300,
        "source",
    );
    let root = tempfile::tempdir().unwrap();
    let store = HistoryStore::open(root.path()).unwrap();
    let id = RunId::new("daily").unwrap();
    let plan = store.prepare(id.clone(), &[]).unwrap();
    let abandoned = plan.stage(&baseline).unwrap();
    assert!(matches!(store.load(&id), Err(HistoryError::MissingRun)));
    drop(abandoned);
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);

    let barrier = Barrier::new(2);
    let results = std::thread::scope(|scope| {
        let writers: Vec<_> = [&baseline, &current]
            .into_iter()
            .map(|report| {
                let barrier = &barrier;
                let plan = &plan;
                scope.spawn(move || {
                    let staged = plan.stage(report);
                    barrier.wait();
                    staged.and_then(|complete| complete.publish())
                })
            })
            .collect();
        writers
            .into_iter()
            .map(|writer| writer.join().unwrap())
            .collect::<Vec<_>>()
    });
    assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
    assert_eq!(
        results
            .iter()
            .filter(|result| matches!(result, Err(HistoryError::DuplicateRun)))
            .count(),
        1
    );
    let saved = store.load(&id).unwrap();
    assert!(saved.report == baseline || saved.report == current);
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
    assert!(matches!(
        store.prepare(id, &[]),
        Err(HistoryError::DuplicateRun)
    ));
}

#[test]
fn missing_corrupt_unknown_version_and_misnamed_entries_have_distinct_errors() {
    let root = tempfile::tempdir().unwrap();
    let store = HistoryStore::open(root.path()).unwrap();
    let id = RunId::new("broken").unwrap();
    let path = root.path().join("run-broken.json");
    fs::write(root.path().join(".lakevitals-unfinished"), "{").unwrap();
    assert!(matches!(store.load(&id), Err(HistoryError::MissingRun)));
    fs::write(&path, "{").unwrap();
    assert!(matches!(store.load(&id), Err(HistoryError::CorruptRun)));

    let report = report(
        &small_files(),
        &[snapshot("orders", &[128, 4096], 100)],
        200,
        "source",
    );
    let mut entry = json!({"history_version": 2, "run_id": "broken", "report": report});
    fs::write(&path, entry.to_string()).unwrap();
    assert!(matches!(
        store.load(&id),
        Err(HistoryError::UnsupportedVersion(2))
    ));
    entry["history_version"] = json!(1);
    entry["run_id"] = json!("elsewhere");
    fs::write(&path, entry.to_string()).unwrap();
    assert!(matches!(store.load(&id), Err(HistoryError::RunIdMismatch)));
    entry["run_id"] = json!("broken");
    entry["report"]["summary"]["checks"]["completed"] = json!("0");
    fs::write(&path, entry.to_string()).unwrap();
    assert!(matches!(store.load(&id), Err(HistoryError::CorruptRun)));
    assert!(matches!(
        store.prepare(id, &[]),
        Err(HistoryError::DuplicateRun)
    ));
    for bad in ["../escape", ".", "UPPER", "a.json", "x/y", "-flag", ""] {
        assert!(
            matches!(RunId::new(bad), Err(HistoryError::InvalidRunId)),
            "{bad}"
        );
    }
}

#[test]
fn history_rejects_ambiguous_scopes_and_writes_inside_sources() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("synthetic-table");
    let log = source.join("_delta_log");
    let child = source.join("history");
    fs::create_dir_all(&log).unwrap();
    fs::create_dir(&child).unwrap();
    let id = RunId::new("sample").unwrap();
    for directory in [&source, &log, &child] {
        let store = HistoryStore::open(directory).unwrap();
        let error = store.prepare(id.clone(), &[]).err().unwrap();
        assert!(matches!(error, HistoryError::Destination(_)));
    }
    let store = HistoryStore::open(root.path()).unwrap();
    let report = report(
        &small_files(),
        &[
            snapshot("orders", &[128, 4096], 100),
            snapshot("orders", &[], 100),
        ],
        200,
        "source",
    );
    let sources = [source.as_path()];
    let plan = store.prepare(id.clone(), &sources).unwrap();
    assert!(matches!(
        plan.stage(&report),
        Err(HistoryError::InvalidScope(ScopeError::DuplicateIdentity))
    ));
    assert!(matches!(store.load(&id), Err(HistoryError::MissingRun)));
    assert_eq!(fs::read_dir(log).unwrap().count(), 0);
}

#[cfg(unix)]
#[test]
fn history_rejects_aliases_into_delta_storage_and_symlink_run_entries() {
    use std::os::unix::fs::symlink;

    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("synthetic-table");
    fs::create_dir_all(source.join("_delta_log")).unwrap();
    let alias = root.path().join("alias");
    symlink(&source, &alias).unwrap();
    let id = RunId::new("example").unwrap();
    let store = HistoryStore::open(&alias).unwrap();
    assert!(matches!(
        store.prepare(id.clone(), &[]),
        Err(HistoryError::Destination(_))
    ));

    symlink(
        source.join("_delta_log"),
        root.path().join("run-example.json"),
    )
    .unwrap();
    let store = HistoryStore::open(root.path()).unwrap();
    assert!(matches!(store.load(&id), Err(HistoryError::CorruptRun)));
}
