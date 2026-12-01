use std::path::Path;

use lakevitals::checks::small_files::{RatioTrigger, evaluate_small_files};
use lakevitals::model::{
    CheckOutcome, Comparison, Metadata, MetricValue, Severity, UnavailableReason, UnixMillis,
};
use lakevitals::sources::delta::LocalDeltaReader;

use super::snapshots::{policy, ratio, snapshot, unavailable, with_inventory};

#[test]
fn exact_cutoff_is_not_small_and_share_equality_triggers_an_evidenced_finding() {
    let source = snapshot(&[128, 1_024, 2_048]);
    let policy = policy(1_024, 1, RatioTrigger::CountShare(ratio(1, 3)));
    let result = evaluate_small_files(&source, &policy).unwrap();
    assert_eq!(result.assessment.outcome(), &CheckOutcome::Findings);
    assert_eq!(result.snapshot, source.identity);
    let finding = &result.assessment.findings()[0];
    assert_eq!(finding.severity, Severity::Warning);
    assert_eq!(finding.thresholds[0].comparison, Comparison::LessThan);
    assert_eq!(finding.thresholds[0].value, MetricValue::Bytes(1_024));
    assert_eq!(
        finding.thresholds[2].comparison,
        Comparison::GreaterThanOrEqual
    );
    let count = result
        .assessment
        .evidence()
        .iter()
        .find(|item| item.metric == "small_file_count")
        .unwrap();
    assert_eq!(count.value.complete_value(), Some(&MetricValue::Count(1)));
    let share = result
        .assessment
        .evidence()
        .iter()
        .find(|item| item.metric == "small_file_count_share")
        .unwrap();
    assert_eq!(share.value.complete_value(), Some(&ratio(1, 3).into()));
    assert_eq!(result.assessment.context(), &policy.context());
}

#[test]
fn count_and_byte_policies_choose_distinct_bases_while_retaining_both_shares() {
    let source = snapshot(&[1, 9, 90]);
    let count = evaluate_small_files(
        &source,
        &policy(10, 1, RatioTrigger::CountShare(ratio(3, 4))),
    )
    .unwrap();
    let bytes = evaluate_small_files(
        &source,
        &policy(10, 1, RatioTrigger::ByteShare(ratio(1, 10))),
    )
    .unwrap();
    assert_eq!(count.assessment.outcome(), &CheckOutcome::Passed);
    assert_eq!(bytes.assessment.outcome(), &CheckOutcome::Findings);
    let profile = bytes.profile.complete_value().unwrap();
    assert_eq!(profile.measured_count_share(), Some(ratio(2, 3)));
    assert_eq!(profile.measured_byte_share(), Some(ratio(10, 100)));
}

#[test]
fn minimum_count_and_healthy_controls_prevent_spurious_findings() {
    let too_few = evaluate_small_files(
        &snapshot(&[1, 1_000]),
        &policy(10, 2, RatioTrigger::CountShare(ratio(1, 2))),
    )
    .unwrap();
    assert_eq!(too_few.assessment.outcome(), &CheckOutcome::Passed);
    let healthy = evaluate_small_files(
        &snapshot(&[1_000, 2_000]),
        &policy(10, 1, RatioTrigger::CountShare(ratio(0, 1))),
    )
    .unwrap();
    assert_eq!(healthy.assessment.outcome(), &CheckOutcome::Passed);
    assert!(healthy.assessment.findings().is_empty());
}

#[test]
fn rational_boundaries_are_not_rounded_into_the_same_decision() {
    let source = snapshot(&[1, 10, 10]);
    let below = policy(
        2,
        1,
        RatioTrigger::CountShare(ratio(333_333_333_333_333_333, 1_000_000_000_000_000_000)),
    );
    let above = policy(
        2,
        1,
        RatioTrigger::CountShare(ratio(333_333_333_333_333_334, 1_000_000_000_000_000_000)),
    );
    assert_eq!(
        evaluate_small_files(&source, &below)
            .unwrap()
            .assessment
            .outcome(),
        &CheckOutcome::Findings
    );
    assert_eq!(
        evaluate_small_files(&source, &above)
            .unwrap()
            .assessment
            .outcome(),
        &CheckOutcome::Passed
    );
}

#[test]
fn known_empty_tables_pass_without_invented_ratio_or_percentile_evidence() {
    for trigger in [
        RatioTrigger::CountShare(ratio(1, 2)),
        RatioTrigger::ByteShare(ratio(1, 2)),
    ] {
        let result = evaluate_small_files(&snapshot(&[]), &policy(10, 1, trigger)).unwrap();
        assert_eq!(result.assessment.outcome(), &CheckOutcome::Passed);
        let profile = result.profile.complete_value().unwrap();
        assert_eq!(profile.measured_bytes, 0);
        assert_eq!(profile.distribution, None);
        assert_eq!(profile.measured_count_share(), None);
        assert_eq!(profile.measured_byte_share(), None);
        assert!(
            !result
                .assessment
                .evidence()
                .iter()
                .any(|item| item.metric.ends_with("_share"))
        );
    }
}

#[test]
fn zero_total_bytes_can_support_count_policy_but_not_a_byte_share_decision() {
    let source = snapshot(&[0, 0]);
    let count = evaluate_small_files(
        &source,
        &policy(10, 1, RatioTrigger::CountShare(ratio(1, 1))),
    )
    .unwrap();
    assert_eq!(count.assessment.outcome(), &CheckOutcome::Findings);
    let bytes = evaluate_small_files(
        &source,
        &policy(10, 1, RatioTrigger::ByteShare(ratio(1, 2))),
    )
    .unwrap();
    assert!(matches!(
        bytes.assessment.outcome(),
        CheckOutcome::NotAssessed(_)
    ));
    assert!(bytes.assessment.findings().is_empty());
    assert_eq!(
        bytes
            .profile
            .complete_value()
            .unwrap()
            .measured_byte_share(),
        None
    );
}

#[test]
fn incomplete_size_or_inventory_coverage_never_becomes_a_pass_or_full_table_finding() {
    for known_size in [1, 1_000] {
        let mut source = snapshot(&[known_size, 1]);
        if let Metadata::Complete(files) = &mut source.metadata.active_files {
            files[1].size_bytes = unavailable(UnavailableReason::Missing);
        }
        let result = evaluate_small_files(
            &source,
            &policy(10, 1, RatioTrigger::CountShare(ratio(1, 2))),
        )
        .unwrap();
        assert!(matches!(
            result.assessment.outcome(),
            CheckOutcome::Partial { .. }
        ));
        assert!(result.assessment.findings().is_empty());
        assert!(
            result
                .assessment
                .evidence()
                .iter()
                .all(|item| matches!(item.value, Metadata::Partial { .. }))
        );
    }
    let Metadata::Complete(files) = snapshot(&[1, 1]).metadata.active_files else {
        unreachable!()
    };
    let partial = with_inventory(Metadata::Partial {
        value: files,
        reason: "Only one partition was collected".into(),
    });
    let result = evaluate_small_files(
        &partial,
        &policy(10, 1, RatioTrigger::CountShare(ratio(1, 1))),
    )
    .unwrap();
    assert!(matches!(
        result.assessment.outcome(),
        CheckOutcome::Partial { .. }
    ));
    assert!(result.assessment.findings().is_empty());
}

#[test]
fn unavailable_inventory_reasons_are_preserved_and_empty_subsets_are_not_healthy() {
    for reason in [
        UnavailableReason::Missing,
        UnavailableReason::Unsupported,
        UnavailableReason::Inaccessible,
        UnavailableReason::NotCollected,
    ] {
        let source = with_inventory(unavailable(reason));
        let result = evaluate_small_files(
            &source,
            &policy(10, 1, RatioTrigger::CountShare(ratio(1, 2))),
        )
        .unwrap();
        assert!(
            matches!(result.assessment.outcome(), CheckOutcome::NotAssessed(unavailable) if unavailable.reason == reason)
        );
        assert!(matches!(result.profile, Metadata::Unavailable(_)));
    }
    let partial = with_inventory(Metadata::Partial {
        value: vec![],
        reason: "Nothing collected yet".into(),
    });
    let result = evaluate_small_files(
        &partial,
        &policy(10, 1, RatioTrigger::CountShare(ratio(1, 2))),
    )
    .unwrap();
    assert!(matches!(
        result.assessment.outcome(),
        CheckOutcome::NotAssessed(_)
    ));
}

#[test]
fn no_complete_sizes_preserves_a_uniform_capability_failure() {
    let mut source = snapshot(&[0, 0]);
    if let Metadata::Complete(files) = &mut source.metadata.active_files {
        for file in files {
            file.size_bytes = unavailable(UnavailableReason::Unsupported);
        }
    }
    let result = evaluate_small_files(
        &source,
        &policy(10, 1, RatioTrigger::CountShare(ratio(1, 2))),
    )
    .unwrap();
    assert!(
        matches!(result.assessment.outcome(), CheckOutcome::NotAssessed(unavailable) if unavailable.reason == UnavailableReason::Unsupported)
    );
    assert!(result.profile.complete_value().is_none());
}

#[test]
fn local_delta_inventory_can_feed_the_pure_evaluator() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/delta/minimal");
    let source = LocalDeltaReader::new()
        .read_snapshot(&root, UnixMillis(5_000))
        .unwrap();
    let result = evaluate_small_files(
        &source,
        &policy(1_024, 1, RatioTrigger::CountShare(ratio(1, 2))),
    )
    .unwrap();
    assert_eq!(result.snapshot.table.id, "lakevitals-synthetic-demo");
    assert_eq!(result.snapshot.revision, "1");
    assert_eq!(result.assessment.outcome(), &CheckOutcome::Findings);
    let profile = result.profile.complete_value().unwrap();
    assert_eq!(profile.small_file_count, 1);
    assert_eq!(profile.small_file_bytes, 128);
    assert_eq!(profile.measured_bytes, 1_048_704);
    assert_eq!(profile.distribution.unwrap().p95_bytes, 1_048_576);
}
