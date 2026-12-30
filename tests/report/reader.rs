use lakevitals::report::{JsonReport, ReportError};
use serde_json::{Value, json};

use super::support::{PRIVATE, mixed_report};

#[test]
fn unknown_versions_and_malformed_fields_return_sanitized_errors() {
    let report = mixed_report();
    let encoded = report.to_json().unwrap();
    let mut wire: Value = serde_json::from_str(&encoded).unwrap();
    wire["schema_version"] = json!(999);
    wire["unknown_layout"] = json!({PRIVATE: "private version-specific field"});
    assert_eq!(
        JsonReport::from_json(&wire.to_string()),
        Err(ReportError::UnsupportedSchemaVersion(999))
    );
    wire["schema_version"] = json!("1");
    assert_eq!(
        JsonReport::from_json(&wire.to_string()),
        Err(ReportError::MissingSchemaVersion)
    );
    wire["schema_version"] = json!(1);
    let error = JsonReport::from_json(&wire.to_string()).unwrap_err();
    assert!(!format!("{error} {error:?}").contains(PRIVATE));
    let bad = encoded.replacen(
        "\"schema_version\": 1",
        "\"schema_version\": 1, \"schema_version\": 1",
        1,
    );
    assert!(matches!(
        JsonReport::from_json(&bad),
        Err(ReportError::InvalidJson { .. })
    ));
    assert!(matches!(
        JsonReport::from_json("{\"schema_version\":"),
        Err(ReportError::InvalidJson { .. })
    ));

    let mut wire: Value = serde_json::from_str(&encoded).unwrap();
    wire["tables"][0]["snapshot"] = json!(["7", "5000", "synthetic", "1"]);
    assert!(JsonReport::from_json(&wire.to_string()).is_err());
    let mut wire: Value = serde_json::from_str(&encoded).unwrap();
    wire["tables"][0]["schema"] = Value::Null;
    assert_eq!(
        JsonReport::from_json(&wire.to_string()),
        Err(ReportError::InvalidShape)
    );
}

#[test]
fn invalid_exact_numbers_and_finding_references_are_rejected() {
    let encoded = mixed_report().to_json().unwrap();
    let valid: Value = serde_json::from_str(&encoded).unwrap();
    for bad in [
        json!(5000),
        json!("05000"),
        json!("+5000"),
        json!("9223372036854775808"),
    ] {
        let mut wire = valid.clone();
        wire["assessed_at_utc_ms"] = bad;
        assert!(matches!(
            JsonReport::from_json(&wire.to_string()),
            Err(ReportError::InvalidJson { .. })
        ));
    }
    let mut wire = valid.clone();
    let evidence = wire["tables"][0]["checks"][0]["evidence"]
        .as_array_mut()
        .unwrap();
    let share = evidence
        .iter_mut()
        .find(|item| item["metric"] == "small_file_count_share")
        .unwrap();
    share["value"]["value"]["denominator"] = json!("0");
    assert!(matches!(
        JsonReport::from_json(&wire.to_string()),
        Err(ReportError::InvalidJson { .. })
    ));

    let mut wire = valid.clone();
    wire["summary"]["prioritized_findings"][0]["table_index"] = json!(2);
    assert_eq!(
        JsonReport::from_json(&wire.to_string()),
        Err(ReportError::InvalidFindingReferences)
    );
    let mut wire = valid.clone();
    wire["summary"]["prioritized_findings"][1] =
        valid["summary"]["prioritized_findings"][0].clone();
    assert_eq!(
        JsonReport::from_json(&wire.to_string()),
        Err(ReportError::InvalidFindingReferences)
    );
    let mut wire = valid;
    wire["summary"]["prioritized_findings"]
        .as_array_mut()
        .unwrap()
        .pop();
    assert_eq!(
        JsonReport::from_json(&wire.to_string()),
        Err(ReportError::InvalidFindingReferences)
    );
}

#[test]
fn malformed_outcomes_cannot_relabel_failed_or_missing_evidence_as_a_pass() {
    let encoded = mixed_report().to_json().unwrap();
    let valid: Value = serde_json::from_str(&encoded).unwrap();
    for (table, check) in [(0, 0), (1, 0), (1, 1), (1, 2)] {
        let mut wire = valid.clone();
        wire["tables"][table]["checks"][check]["outcome"] = json!({"status":"passed"});
        assert_eq!(
            JsonReport::from_json(&wire.to_string()),
            Err(ReportError::InvalidOutcome)
        );
    }
}
