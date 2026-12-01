use std::path::Path;

use lakevitals::checks::recency::{RecencyError, evaluate_update_recency};
use lakevitals::model::{
    CheckOutcome, Comparison, Metadata, MetricValue, Severity, UnavailableMetadata,
    UnavailableReason, UnixMillis,
};
use lakevitals::sources::delta::LocalDeltaReader;

use super::metadata::unavailable;
use super::support::{policy, snapshot};

#[test]
fn fixed_time_before_at_and_after_deadline_is_exact_and_repeatable() {
    let source = snapshot(1_000);
    let policy = policy(Some(1_000), 200);
    for (assessed_at, expected_age, expected_outcome) in [
        (1_000, 0, CheckOutcome::Passed),
        (2_199, 1_199, CheckOutcome::Passed),
        (2_200, 1_200, CheckOutcome::Passed),
        (2_201, 1_201, CheckOutcome::Findings),
    ] {
        let result = evaluate_update_recency(&source, &policy, UnixMillis(assessed_at)).unwrap();
        assert_eq!(result.assessment.outcome(), &expected_outcome);
        assert_eq!(result.age_millis, Metadata::Complete(expected_age));
        assert_eq!(result.assessed_at, UnixMillis(assessed_at));
        assert_eq!(result.snapshot, source.identity);
        assert_eq!(result.assessment.context(), &policy.context());
        assert_eq!(
            result,
            evaluate_update_recency(&source, &policy, UnixMillis(assessed_at)).unwrap()
        );
    }
}

#[test]
fn zero_grace_uses_the_cadence_boundary_without_rounding() {
    let source = snapshot(0);
    let policy = policy(Some(1), 0);
    assert_eq!(
        evaluate_update_recency(&source, &policy, UnixMillis(1))
            .unwrap()
            .assessment
            .outcome(),
        &CheckOutcome::Passed
    );
    assert_eq!(
        evaluate_update_recency(&source, &policy, UnixMillis(2))
            .unwrap()
            .assessment
            .outcome(),
        &CheckOutcome::Findings
    );
}

#[test]
fn overdue_finding_is_supported_by_complete_timestamp_policy_and_age_evidence() {
    let source = snapshot(100);
    let policy = policy(Some(1_000), 200);
    let result = evaluate_update_recency(&source, &policy, UnixMillis(1_301)).unwrap();
    assert_eq!(result.assessment.outcome(), &CheckOutcome::Findings);
    let evidence = result.assessment.evidence();
    assert_eq!(evidence.len(), 6);
    for (metric, value) in [
        (
            "assessment_timestamp",
            MetricValue::Timestamp(UnixMillis(1_301)),
        ),
        ("commit_timestamp", MetricValue::Timestamp(UnixMillis(100))),
        ("commit_age_millis", MetricValue::DurationMillis(1_201)),
        (
            "expected_cadence_millis",
            MetricValue::DurationMillis(1_000),
        ),
        ("grace_millis", MetricValue::DurationMillis(200)),
        ("maximum_age_millis", MetricValue::DurationMillis(1_200)),
    ] {
        let item = evidence.iter().find(|item| item.metric == metric).unwrap();
        assert_eq!(item.value, Metadata::Complete(value));
        assert!(!item.provenance.is_empty());
    }
    assert_eq!(
        evidence
            .iter()
            .find(|item| item.metric == "commit_timestamp")
            .unwrap()
            .provenance,
        source
            .metadata
            .last_commit
            .complete_value()
            .unwrap()
            .provenance
    );
    let finding = &result.assessment.findings()[0];
    assert_eq!(finding.severity, Severity::Warning);
    assert_eq!(finding.thresholds[0].metric, "commit_age_millis");
    assert_eq!(finding.thresholds[0].comparison, Comparison::GreaterThan);
    assert_eq!(
        finding.thresholds[0].value,
        MetricValue::DurationMillis(1_200)
    );
    assert!(finding.observation.contains("1201 ms"));
    assert!(finding.recommendation.contains("Review"));
    assert!(
        finding
            .limitations
            .iter()
            .any(|text| text.contains("does not measure event-time freshness"))
    );
    assert!(
        finding
            .limitations
            .iter()
            .any(|text| text.contains("maintenance commits"))
    );
}

#[test]
fn intentionally_unconfigured_cadence_never_passes_or_fabricates_age() {
    for committed_at in [i64::MIN, 0, i64::MAX] {
        let result =
            evaluate_update_recency(&snapshot(committed_at), &policy(None, 0), UnixMillis(0))
                .unwrap();
        assert!(
            matches!(result.assessment.outcome(), CheckOutcome::NotAssessed(reason) if reason.reason == UnavailableReason::NotCollected && reason.detail.contains("No expected update cadence"))
        );
        assert!(matches!(result.age_millis, Metadata::Unavailable(_)));
        assert!(result.assessment.findings().is_empty());
        assert!(result.assessment.evidence().is_empty());
        assert!(
            result
                .assessment
                .context()
                .policy
                .revision
                .contains("cadence-ms=none")
        );
    }
}

#[test]
fn all_unavailable_timestamp_reasons_remain_unassessed_with_original_details() {
    for reason in [
        UnavailableReason::Missing,
        UnavailableReason::Unsupported,
        UnavailableReason::Inaccessible,
        UnavailableReason::NotCollected,
    ] {
        let detail = UnavailableMetadata {
            reason,
            detail: "Exact snapshot commit timestamp is unavailable".into(),
        };
        let mut source = snapshot(0);
        source.metadata.last_commit = Metadata::Unavailable(detail.clone());
        let result =
            evaluate_update_recency(&source, &policy(Some(1), 0), UnixMillis(5_000)).unwrap();
        assert_eq!(
            result.assessment.outcome(),
            &CheckOutcome::NotAssessed(detail.clone())
        );
        assert_eq!(result.age_millis, Metadata::Unavailable(detail));
        assert!(result.assessment.findings().is_empty());
        assert!(result.assessment.evidence().is_empty());
    }
}

#[test]
fn partial_timestamps_retain_provenance_without_definitive_age_pass_or_finding() {
    for committed_at in [0, 5_000, i64::MAX] {
        let mut source = snapshot(committed_at);
        let value = source
            .metadata
            .last_commit
            .complete_value()
            .unwrap()
            .clone();
        source.metadata.last_commit = Metadata::Partial {
            value: value.clone(),
            reason: "Snapshot timestamp provenance is incomplete".into(),
        };
        let result =
            evaluate_update_recency(&source, &policy(Some(1), 0), UnixMillis(5_000)).unwrap();
        assert_eq!(
            result.assessment.outcome(),
            &CheckOutcome::Partial {
                reason: "Snapshot timestamp provenance is incomplete".into()
            }
        );
        assert!(matches!(result.age_millis, Metadata::Unavailable(_)));
        assert!(result.assessment.findings().is_empty());
        assert!(
            !result
                .assessment
                .evidence()
                .iter()
                .any(|item| item.metric == "commit_age_millis")
        );
        let timestamp = result
            .assessment
            .evidence()
            .iter()
            .find(|item| item.metric == "commit_timestamp")
            .unwrap();
        assert_eq!(timestamp.provenance, value.provenance);
        assert_eq!(
            timestamp.value,
            Metadata::Partial {
                value: MetricValue::Timestamp(UnixMillis(committed_at)),
                reason: "Snapshot timestamp provenance is incomplete".into()
            }
        );
    }
}

#[test]
fn future_timestamps_including_excessive_skew_are_typed_errors_even_with_grace() {
    for (committed_at, assessed_at, ahead_millis) in [
        (1, 0, 1),
        (1_000_000, 0, 1_000_000),
        (i64::MAX, i64::MIN, u64::MAX),
        (-1, -2, 1),
    ] {
        let error = evaluate_update_recency(
            &snapshot(committed_at),
            &policy(Some(1), u64::MAX - 1),
            UnixMillis(assessed_at),
        )
        .unwrap_err();
        assert_eq!(error, RecencyError::FutureCommit { ahead_millis });
        assert!(error.to_string().contains(&format!("{ahead_millis} ms")));
    }
}

#[test]
fn negative_epochs_and_unsigned_extreme_ages_do_not_overflow_or_saturate() {
    for (committed_at, assessed_at, age) in [
        (-2_000, -500, 1_500),
        (-1, 1, 2),
        (i64::MIN, i64::MIN, 0),
        (i64::MAX, i64::MAX, 0),
        (i64::MIN, i64::MAX, u64::MAX),
    ] {
        let result = evaluate_update_recency(
            &snapshot(committed_at),
            &policy(Some(1), 0),
            UnixMillis(assessed_at),
        )
        .unwrap();
        assert_eq!(result.age_millis, Metadata::Complete(age));
        assert_eq!(
            result.assessment.outcome(),
            &if age > 1 {
                CheckOutcome::Findings
            } else {
                CheckOutcome::Passed
            }
        );
    }
    let source = snapshot(i64::MIN);
    assert_eq!(
        evaluate_update_recency(&source, &policy(Some(u64::MAX), 0), UnixMillis(i64::MAX))
            .unwrap()
            .assessment
            .outcome(),
        &CheckOutcome::Passed
    );
    assert_eq!(
        evaluate_update_recency(
            &source,
            &policy(Some(u64::MAX - 1), 0),
            UnixMillis(i64::MAX)
        )
        .unwrap()
        .assessment
        .outcome(),
        &CheckOutcome::Findings
    );
}

#[test]
fn assessment_uses_only_required_commit_evidence_and_explicit_time() {
    let mut source = snapshot(0);
    source.metadata.schema = unavailable(UnavailableReason::Unsupported);
    source.metadata.active_files = unavailable(UnavailableReason::Inaccessible);
    source.identity.collected_at = UnixMillis(i64::MAX);
    let result =
        evaluate_update_recency(&source, &policy(Some(1_000), 0), UnixMillis(1_001)).unwrap();
    assert_eq!(result.age_millis, Metadata::Complete(1_001));
    assert_eq!(result.assessment.outcome(), &CheckOutcome::Findings);
}

#[test]
fn empty_table_still_uses_commit_recency_and_selected_severity() {
    let source = snapshot(0);
    let policy = lakevitals::checks::recency::RecencyPolicy::new(
        "critical",
        std::num::NonZeroU64::new(1),
        0,
        Severity::Critical,
    )
    .unwrap();
    let result = evaluate_update_recency(&source, &policy, UnixMillis(2)).unwrap();
    assert_eq!(
        source.metadata.active_files.complete_value().unwrap().len(),
        0
    );
    assert_eq!(result.assessment.findings()[0].severity, Severity::Critical);
}

#[test]
fn exact_snapshot_delta_timestamp_can_feed_the_pure_evaluator() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/delta/minimal");
    let source = LocalDeltaReader::new()
        .read_snapshot(&root, UnixMillis(9_000))
        .unwrap();
    let result =
        evaluate_update_recency(&source, &policy(Some(1_000), 0), UnixMillis(5_000)).unwrap();
    assert_eq!(result.snapshot.table.id, "lakevitals-synthetic-demo");
    assert_eq!(result.snapshot.revision, "1");
    assert_eq!(result.age_millis, Metadata::Complete(4_800));
    assert_eq!(result.assessment.outcome(), &CheckOutcome::Findings);
    assert_eq!(
        result
            .assessment
            .evidence()
            .iter()
            .find(|item| item.metric == "commit_timestamp")
            .unwrap()
            .provenance,
        source
            .metadata
            .last_commit
            .complete_value()
            .unwrap()
            .provenance
    );
}
