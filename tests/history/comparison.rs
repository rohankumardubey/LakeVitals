use lakevitals::{
    diagnostics::{DiagnosticInput, DiagnosticRunner, RulePolicies},
    history::{ComparisonError, ComparisonLimit, FindingKind, FindingStatus, RunSide, compare},
    model::{Metadata, ScanError, ScanErrorKind, UnavailableReason, UnixMillis},
    report::{JsonReport, ReportOutcome, ReportTarget, SourceErrorCode},
    summary::AssessmentSummary,
};
use serde_json::{Value, json};

use super::{
    diagnostic_snapshots::snapshot,
    metadata,
    support::{config, report, small_files},
};

#[test]
fn differences_follow_identity_and_exact_evidence_even_when_request_order_changes() {
    let baseline = report(
        &small_files(),
        &[
            snapshot("present", &[128, 4096], 100),
            snapshot("worse", &[128, 4096], 100),
            snapshot("resolved", &[128, 4096], 100),
            snapshot("new", &[4096, 4096], 100),
            snapshot("changed", &[128, 128], 100),
        ],
        200,
        "source",
    );
    let current = report(
        &small_files(),
        &[
            snapshot("changed", &[128, 4096], 100),
            snapshot("new", &[128, 4096], 100),
            snapshot("present", &[128, 4096, 128, 4096], 100),
            snapshot("resolved", &[4096, 4096], 100),
            snapshot("worse", &[128, 128], 100),
        ],
        300,
        "source",
    );

    let results = compare(&baseline, &current).unwrap();
    assert!(results.is_complete());
    assert_eq!(
        (results.baseline_at_utc_ms, results.current_at_utc_ms),
        (200, 300)
    );
    let changes: Vec<_> = results
        .tables
        .iter()
        .map(|table| {
            let changes = table.checks.as_ref().unwrap()[0].changes.as_ref().unwrap();
            assert_eq!(changes.len(), 1);
            assert_eq!(changes[0].kind, FindingKind::SmallFiles);
            (
                table.identity.table_id.as_deref().unwrap(),
                changes[0].status,
            )
        })
        .collect();
    assert_eq!(
        changes,
        [
            ("changed", FindingStatus::Changed),
            ("new", FindingStatus::New),
            ("present", FindingStatus::Persistent),
            ("resolved", FindingStatus::Resolved),
            ("worse", FindingStatus::Worsened),
        ]
    );
}

#[test]
fn source_policy_rule_adapter_and_model_compatibility_are_explicit() {
    let data = [snapshot("orders", &[128, 4096], 100)];
    let baseline = report(&small_files(), &data, 200, "source");
    let other_source = report(&small_files(), &data, 300, "another-source");
    assert_eq!(
        compare(&baseline, &other_source).unwrap_err(),
        ComparisonError::ScopeMismatch
    );
    let earlier = report(&small_files(), &data, 100, "source");
    assert_eq!(
        compare(&baseline, &earlier).unwrap_err(),
        ComparisonError::TimeOrder
    );

    let current = report(&small_files(), &data, 300, "source");
    let format = edit(&current, "/tables/0/identity/format", json!("iceberg"));
    assert_eq!(
        compare(&baseline, &format).unwrap_err(),
        ComparisonError::ScopeMismatch
    );
    let unknown_before = edit(&baseline, "/tables/0/identity/format", json!("other"));
    let unknown_after = edit(&current, "/tables/0/identity/format", json!("other"));
    assert_eq!(
        compare(&unknown_before, &unknown_after).unwrap().tables[0]
            .checks
            .as_ref()
            .unwrap_err(),
        &ComparisonLimit::UnknownFormat
    );
    let model = edit(&current, "/model_version", json!(99));
    assert_eq!(
        compare(&baseline, &model).unwrap_err(),
        ComparisonError::ModelVersion
    );
    let adapter = edit(&current, "/tables/0/snapshot/adapter_version", json!("2"));
    assert_eq!(
        compare(&baseline, &adapter).unwrap().tables[0]
            .checks
            .as_ref()
            .unwrap_err(),
        &ComparisonLimit::AdapterMismatch
    );
    let rule = edit(
        &current,
        "/tables/0/checks/0/context/rule_version",
        json!("2"),
    );
    assert_eq!(
        limit(&baseline, &rule),
        ComparisonLimit::RuleVersionMismatch
    );

    let mut conf: Value =
        serde_json::from_str(include_str!("../../lakevitals.example.json")).unwrap();
    conf["rules"]["small_files"]["cutoff_bytes"] = json!(256);
    let newer = lakevitals::config::ScanConfig::from_json(
        &conf.to_string(),
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
    )
    .unwrap();
    let selected = RulePolicies::new(newer.rules().small_files().cloned(), None, None);
    let changed = report(&selected, &data, 300, "source");
    assert_eq!(limit(&baseline, &changed), ComparisonLimit::PolicyMismatch);

    let no_checks = report(&RulePolicies::default(), &data, 300, "source");
    assert_eq!(
        limit(&baseline, &no_checks),
        ComparisonLimit::CheckNotSelected(RunSide::Current)
    );
}

#[test]
fn incomplete_checks_and_failed_sources_cannot_resolve_a_finding() {
    let snapshot = snapshot("orders", &[128, 4096], 100);
    let policies = small_files();
    let baseline = report(&policies, std::slice::from_ref(&snapshot), 200, "source");

    let mut partial = snapshot.clone();
    if let Metadata::Complete(files) = &mut partial.metadata.active_files {
        files[1].size_bytes = metadata::unavailable(UnavailableReason::Missing);
    }
    let partial = report(&policies, &[partial], 300, "source");
    assert!(matches!(
        limit(&baseline, &partial),
        ComparisonLimit::IncompleteCheck(RunSide::Current, ReportOutcome::Partial { .. })
    ));

    let mut missing = snapshot.clone();
    missing.metadata.active_files = metadata::unavailable(UnavailableReason::Missing);
    let unavailable = report(&policies, std::slice::from_ref(&missing), 300, "source");
    assert!(matches!(
        limit(&baseline, &unavailable),
        ComparisonLimit::IncompleteCheck(RunSide::Current, ReportOutcome::NotAssessed { .. })
    ));
    let incomplete_baseline = report(&policies, &[missing], 100, "source");
    assert!(matches!(
        limit(&incomplete_baseline, &baseline),
        ComparisonLimit::IncompleteCheck(RunSide::Baseline, ReportOutcome::NotAssessed { .. })
    ));

    let mut duplicate = snapshot.clone();
    if let Metadata::Complete(files) = &mut duplicate.metadata.active_files {
        files[1].path = files[0].path.clone();
    }
    let errored = report(&policies, &[duplicate], 300, "source");
    assert!(matches!(
        limit(&baseline, &errored),
        ComparisonLimit::IncompleteCheck(RunSide::Current, ReportOutcome::Error { .. })
    ));

    let run =
        DiagnosticRunner::new(&policies, UnixMillis(300)).run([DiagnosticInput::SourceFailed {
            table: snapshot.identity.table,
            error: ScanError {
                kind: ScanErrorKind::NotFound,
                message: "private input".into(),
            },
        }]);
    let failed = JsonReport::from_summary(
        &AssessmentSummary::from_run(&run),
        &[ReportTarget::new("source")],
    )
    .unwrap();
    assert_eq!(
        compare(&baseline, &failed).unwrap().tables[0]
            .checks
            .as_ref()
            .unwrap_err(),
        &ComparisonLimit::SourceFailed(RunSide::Current, SourceErrorCode::NotFound)
    );
}

#[test]
fn finding_meaning_survives_reordering_and_same_revision_recency_can_worsen() {
    let config = config();
    let policies = RulePolicies::new(
        None,
        config.rules().recency().cloned(),
        config.rules().partitions().cloned(),
    );
    let before = report(
        &policies,
        &[snapshot("orders", &[128, 4096], 100)],
        2_000,
        "source",
    );
    let mut wire: Value = serde_json::from_str(&before.to_json().unwrap()).unwrap();
    wire["tables"][0]["checks"][1]["findings"]
        .as_array_mut()
        .unwrap()
        .reverse();
    for reference in wire["summary"]["prioritized_findings"]
        .as_array_mut()
        .unwrap()
    {
        if reference["check_index"] == 1 {
            reference["finding_index"] = json!(1 - reference["finding_index"].as_u64().unwrap());
        }
    }
    let before = JsonReport::from_json(&wire.to_string()).unwrap();
    let after = report(
        &policies,
        &[snapshot("orders", &[128, 128], 100)],
        3_000,
        "source",
    );
    let result = compare(&before, &after).unwrap();
    let table = &result.tables[0];
    assert_eq!(
        table.baseline_revision.unwrap().revision,
        table.current_revision.unwrap().revision
    );
    let checks = table.checks.as_ref().unwrap();
    let partition = checks[0].changes.as_ref().unwrap();
    assert_eq!(
        (partition[0].kind, partition[0].status),
        (FindingKind::TinyPartitions, FindingStatus::Worsened)
    );
    assert_eq!(
        (partition[1].kind, partition[1].status),
        (FindingKind::PartitionConcentration, FindingStatus::Resolved)
    );
    let recency = &checks[1].changes.as_ref().unwrap()[0];
    assert_eq!(
        (recency.kind, recency.status),
        (FindingKind::UpdateRecency, FindingStatus::Worsened)
    );

    let mut invalid: Value = serde_json::from_str(&after.to_json().unwrap()).unwrap();
    invalid["tables"][0]["checks"][0]["evidence"]
        .as_array_mut()
        .unwrap()
        .retain(|entry| entry["metric"] != "commit_age_millis");
    let invalid = JsonReport::from_json(&invalid.to_string()).unwrap();
    let result = compare(&before, &invalid).unwrap();
    assert_eq!(
        result.tables[0].checks.as_ref().unwrap()[1]
            .changes
            .as_ref()
            .unwrap_err(),
        &ComparisonLimit::FindingSemantics
    );
}

fn limit(baseline: &JsonReport, current: &JsonReport) -> ComparisonLimit {
    let result = compare(baseline, current).unwrap();
    assert!(!result.is_complete());
    *result.tables[0].checks.as_ref().unwrap()[0]
        .changes
        .as_ref()
        .unwrap_err()
}

fn edit(report: &JsonReport, field: &str, value: Value) -> JsonReport {
    let mut wire: Value = serde_json::from_str(&report.to_json().unwrap()).unwrap();
    *wire.pointer_mut(field).unwrap() = value;
    JsonReport::from_json(&wire.to_string()).unwrap()
}
