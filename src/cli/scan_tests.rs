use std::path::Path;

use serde_json::{Value, json};

use lakevitals::model::TableAssessment;

use super::{LocalDeltaReader, ScanConfig, UnixMillis, assess};

#[test]
fn each_source_loads_once_in_request_order_with_one_assessment_instant() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut input: Value =
        serde_json::from_str(include_str!("../../lakevitals.example.json")).unwrap();
    input["tables"].as_array_mut().unwrap().push(json!({
        "id": "missing", "source": "local_delta", "path": "tests/fixtures/delta/nonexistent",
    }));
    let config = ScanConfig::from_json(&input.to_string(), base).unwrap();
    let reader = LocalDeltaReader::new();
    let time = UnixMillis(5_000);
    let mut calls = Vec::new();
    let run = assess(&config, time, |path, collected_at| {
        calls.push((path.to_owned(), collected_at));
        reader.read_snapshot(path, collected_at)
    });

    assert_eq!(
        calls,
        [
            (base.join("tests/fixtures/delta/minimal"), time),
            (base.join("tests/fixtures/delta/nonexistent"), time),
        ]
    );
    assert_eq!(run.assessed_at, time);
    let [
        TableAssessment::Assessed { snapshot, checks },
        TableAssessment::Failed { skipped_checks, .. },
    ] = run.tables.as_slice()
    else {
        panic!("expected one loaded and one failed table")
    };
    assert_eq!(snapshot.collected_at, time);
    assert_eq!(snapshot.revision, "1");
    assert_eq!(checks.len(), 3);
    assert_eq!(skipped_checks.len(), 3);
}
