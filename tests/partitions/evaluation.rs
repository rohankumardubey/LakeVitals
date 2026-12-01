use std::path::Path;

use lakevitals::checks::partitions::{ImbalanceTrigger, evaluate_partitions};
use lakevitals::model::{
    CheckOutcome, Comparison, Metadata, MetricValue, Severity, UnavailableReason, UnixMillis,
};
use lakevitals::sources::delta::LocalDeltaReader;

use super::metadata::unavailable;
use super::support::{policy, ratio, snapshot};

#[test]
fn balanced_complete_layout_passes_with_reproducible_complete_evidence() {
    let mut source = snapshot(&[("a", 100), ("b", 100)]);
    source.metadata.schema = unavailable(UnavailableReason::Unsupported);
    source.metadata.last_commit = unavailable(UnavailableReason::Missing);
    let policy = policy(
        100,
        ratio(1, 2),
        2,
        ImbalanceTrigger::FileShare(ratio(3, 4)),
    );
    let result = evaluate_partitions(&source, &policy).unwrap();
    assert_eq!(result.assessment.outcome(), &CheckOutcome::Passed);
    assert_eq!(result.snapshot, source.identity);
    assert_eq!(result.assessment.context(), &policy.context());
    assert_eq!(result, evaluate_partitions(&source, &policy).unwrap());
    assert!(
        result
            .assessment
            .evidence()
            .iter()
            .all(|item| matches!(item.value, Metadata::Complete(_)) && !item.provenance.is_empty())
    );
    let files = result
        .assessment
        .evidence()
        .iter()
        .find(|item| item.metric == "partition_files_p50")
        .unwrap();
    let bytes = result
        .assessment
        .evidence()
        .iter()
        .find(|item| item.metric == "partition_bytes_p50")
        .unwrap();
    assert_eq!(files.value, Metadata::Complete(MetricValue::Count(1)));
    assert_eq!(bytes.value, Metadata::Complete(MetricValue::Bytes(100)));
}

#[test]
fn tiny_cutoff_is_exclusive_and_minimum_share_is_inclusive() {
    let source = snapshot(&[("a", 99), ("b", 100)]);
    let policy = policy(
        100,
        ratio(1, 2),
        2,
        ImbalanceTrigger::FileShare(ratio(3, 4)),
    );
    let result = evaluate_partitions(&source, &policy).unwrap();
    assert_eq!(result.assessment.outcome(), &CheckOutcome::Findings);
    assert_eq!(result.assessment.findings().len(), 1);
    let finding = &result.assessment.findings()[0];
    assert_eq!(finding.severity, Severity::Warning);
    assert_eq!(finding.thresholds[0].metric, "partition_bytes");
    assert_eq!(finding.thresholds[0].comparison, Comparison::LessThan);
    assert_eq!(finding.thresholds[0].value, MetricValue::Bytes(100));
    assert_eq!(
        finding.thresholds[2].comparison,
        Comparison::GreaterThanOrEqual
    );
    assert_eq!(finding.thresholds[2].value, ratio(1, 2).into());
    assert!(finding.observation.contains("1 of 2"));
    assert!(finding.recommendation.contains("query filters"));
    assert!(
        finding
            .limitations
            .iter()
            .any(|text| text.contains("do not measure workload skew"))
    );
    let measured = result
        .assessment
        .evidence()
        .iter()
        .find(|item| item.metric == "tiny_partition_share")
        .unwrap();
    assert_eq!(measured.value, Metadata::Complete(ratio(1, 2).into()));
}

#[test]
fn concentration_boundary_is_exact_including_fractions_that_float_rounding_would_merge() {
    let source = snapshot(&[("a", 100), ("a", 100), ("a", 100), ("b", 100)]);
    for (minimum, outcome) in [
        (
            ratio(749_999_999_999_999_999, 1_000_000_000_000_000_000),
            CheckOutcome::Findings,
        ),
        (ratio(3, 4), CheckOutcome::Findings),
        (
            ratio(750_000_000_000_000_001, 1_000_000_000_000_000_000),
            CheckOutcome::Passed,
        ),
    ] {
        let result = evaluate_partitions(
            &source,
            &policy(100, ratio(1, 2), 2, ImbalanceTrigger::FileShare(minimum)),
        )
        .unwrap();
        assert_eq!(result.assessment.outcome(), &outcome);
        if let Some(finding) = result.assessment.findings().first() {
            assert_eq!(finding.thresholds[0].metric, "largest_partition_file_share");
            assert_eq!(
                finding.thresholds[0].comparison,
                Comparison::GreaterThanOrEqual
            );
            assert_eq!(finding.thresholds[0].value, minimum.into());
            assert!(finding.observation.contains("3/4"));
            assert!(
                finding
                    .likely_impact
                    .contains("does not establish workload skew")
            );
        }
    }
}

#[test]
fn count_and_byte_concentration_choose_distinct_bases_and_both_shares_are_recorded() {
    let source = snapshot(&[("a", 1), ("a", 1), ("a", 1), ("b", 997)]);
    let files = evaluate_partitions(
        &source,
        &policy(
            100,
            ratio(1, 2),
            2,
            ImbalanceTrigger::FileShare(ratio(9, 10)),
        ),
    )
    .unwrap();
    let bytes = evaluate_partitions(
        &source,
        &policy(
            100,
            ratio(1, 2),
            2,
            ImbalanceTrigger::ByteShare(ratio(9, 10)),
        ),
    )
    .unwrap();
    assert_eq!(files.assessment.findings().len(), 1); // Tiny partitions only.
    assert_eq!(bytes.assessment.findings().len(), 2);
    let profile = bytes.profile.complete_value().unwrap();
    assert_eq!(profile.largest_partition_file_share(), Some(ratio(3, 4)));
    assert_eq!(
        profile.largest_partition_byte_share(),
        Some(ratio(997, 1_000))
    );
    for (metric, share) in [
        ("largest_partition_file_share", ratio(3, 4)),
        ("largest_partition_byte_share", ratio(997, 1_000)),
    ] {
        assert_eq!(
            bytes
                .assessment
                .evidence()
                .iter()
                .find(|item| item.metric == metric)
                .unwrap()
                .value,
            Metadata::Complete(share.into())
        );
    }
    assert_eq!(
        bytes.assessment.findings()[1].thresholds[0].metric,
        "largest_partition_byte_share"
    );
}

#[test]
fn zero_minimum_tiny_share_does_not_find_a_population_without_tiny_partitions() {
    let source = snapshot(&[("a", 100), ("b", 100)]);
    let result = evaluate_partitions(
        &source,
        &policy(
            100,
            ratio(0, 1),
            2,
            ImbalanceTrigger::FileShare(ratio(3, 4)),
        ),
    )
    .unwrap();
    assert_eq!(result.assessment.outcome(), &CheckOutcome::Passed);
}

#[test]
fn empty_single_and_below_minimum_populations_are_not_assessed_not_healthy() {
    for rows in [vec![], vec![("a", 1)], vec![("a", 1), ("b", 1)]] {
        let source = snapshot(&rows);
        let result = evaluate_partitions(
            &source,
            &policy(
                100,
                ratio(1, 2),
                3,
                ImbalanceTrigger::FileShare(ratio(3, 4)),
            ),
        )
        .unwrap();
        assert!(
            matches!(result.assessment.outcome(), CheckOutcome::NotAssessed(reason) if reason.detail.contains("below the configured minimum"))
        );
        assert!(result.profile.complete_value().is_some());
        assert!(result.assessment.findings().is_empty());
    }
    let source = snapshot(&[("a", 100), ("b", 100), ("c", 100)]);
    let result = evaluate_partitions(
        &source,
        &policy(
            100,
            ratio(1, 2),
            3,
            ImbalanceTrigger::FileShare(ratio(3, 4)),
        ),
    )
    .unwrap();
    assert_eq!(result.assessment.outcome(), &CheckOutcome::Passed);
}

#[test]
fn zero_bytes_are_known_tiny_groups_but_have_no_byte_share() {
    let source = snapshot(&[("a", 0), ("b", 0)]);
    let files = evaluate_partitions(
        &source,
        &policy(1, ratio(1, 1), 2, ImbalanceTrigger::FileShare(ratio(3, 4))),
    )
    .unwrap();
    assert_eq!(files.assessment.outcome(), &CheckOutcome::Findings);
    assert_eq!(files.assessment.findings().len(), 1);
    assert_eq!(
        files.profile.complete_value().unwrap().tiny_partition_count,
        2
    );
    assert!(
        !files
            .assessment
            .evidence()
            .iter()
            .any(|item| item.metric == "largest_partition_byte_share")
    );
    let bytes = evaluate_partitions(
        &source,
        &policy(1, ratio(1, 1), 2, ImbalanceTrigger::ByteShare(ratio(3, 4))),
    )
    .unwrap();
    assert!(
        matches!(bytes.assessment.outcome(), CheckOutcome::NotAssessed(reason) if reason.detail.contains("undefined"))
    );
    assert!(bytes.assessment.findings().is_empty());
    assert_eq!(
        bytes
            .profile
            .complete_value()
            .unwrap()
            .largest_partition_byte_share(),
        None
    );
}

#[test]
fn partial_inventory_keys_or_sizes_never_pass_or_establish_full_table_findings() {
    for size in [1, 1_000] {
        for gap in ["inventory", "size", "partial-size", "keys", "partial-keys"] {
            let mut source = snapshot(&[("a", size), ("b", size)]);
            if gap == "inventory" {
                source.metadata.active_files = Metadata::Partial {
                    value: source
                        .metadata
                        .active_files
                        .complete_value()
                        .unwrap()
                        .clone(),
                    reason: "Incomplete table inventory".into(),
                };
            } else if let Metadata::Complete(files) = &mut source.metadata.active_files {
                match gap {
                    "size" => files[0].size_bytes = unavailable(UnavailableReason::Missing),
                    "partial-size" => {
                        files[0].size_bytes = Metadata::Partial {
                            value: size,
                            reason: "Incomplete size".into(),
                        }
                    }
                    "keys" => files[0].partition_values = unavailable(UnavailableReason::Missing),
                    "partial-keys" => {
                        files[0].partition_values = Metadata::Partial {
                            value: files[0].partition_values.complete_value().unwrap().clone(),
                            reason: "Incomplete keys".into(),
                        }
                    }
                    _ => unreachable!(),
                }
            }
            let result = evaluate_partitions(
                &source,
                &policy(
                    100,
                    ratio(1, 2),
                    2,
                    ImbalanceTrigger::FileShare(ratio(3, 4)),
                ),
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
    }
    let mut source = snapshot(&[]);
    source.metadata.active_files = Metadata::Partial {
        value: vec![],
        reason: "No entries collected yet".into(),
    };
    let result = evaluate_partitions(
        &source,
        &policy(
            100,
            ratio(1, 2),
            2,
            ImbalanceTrigger::FileShare(ratio(3, 4)),
        ),
    )
    .unwrap();
    assert!(matches!(
        result.assessment.outcome(),
        CheckOutcome::Partial { .. }
    ));
    assert!(
        !result
            .assessment
            .evidence()
            .iter()
            .any(|item| item.metric.ends_with("_share") || item.metric.contains("_p50"))
    );
}

#[test]
fn unavailable_declarations_or_inventory_and_unpartitioned_tables_are_not_assessed() {
    let policy = policy(
        100,
        ratio(1, 2),
        2,
        ImbalanceTrigger::FileShare(ratio(3, 4)),
    );
    for reason in [
        UnavailableReason::Missing,
        UnavailableReason::Unsupported,
        UnavailableReason::Inaccessible,
        UnavailableReason::NotCollected,
    ] {
        for field in ["columns", "inventory"] {
            let mut source = snapshot(&[("a", 1), ("b", 1)]);
            match field {
                "columns" => source.metadata.partition_columns = unavailable(reason),
                _ => source.metadata.active_files = unavailable(reason),
            }
            let result = evaluate_partitions(&source, &policy).unwrap();
            assert!(
                matches!(result.assessment.outcome(), CheckOutcome::NotAssessed(unavailable) if unavailable.reason == reason)
            );
        }
    }
    let mut source = snapshot(&[]);
    source.metadata.partition_columns = Metadata::Complete(vec![]);
    let result = evaluate_partitions(&source, &policy).unwrap();
    assert!(
        matches!(result.assessment.outcome(), CheckOutcome::NotAssessed(reason) if reason.detail.contains("unpartitioned"))
    );
    source.metadata.partition_columns = Metadata::Partial {
        value: vec!["region".into()],
        reason: "Unknown full declarations".into(),
    };
    let result = evaluate_partitions(&source, &policy).unwrap();
    assert!(
        matches!(result.assessment.outcome(), CheckOutcome::NotAssessed(reason) if reason.detail.contains("Unknown full declarations"))
    );
}

#[test]
fn local_delta_partition_metadata_feeds_tiny_and_concentration_findings() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/delta/minimal");
    let source = LocalDeltaReader::new()
        .read_snapshot(&path, UnixMillis(5_000))
        .unwrap();
    let result = evaluate_partitions(
        &source,
        &policy(
            1_024,
            ratio(1, 2),
            2,
            ImbalanceTrigger::ByteShare(ratio(3, 4)),
        ),
    )
    .unwrap();
    assert_eq!(result.snapshot.table.id, "lakevitals-synthetic-demo");
    assert_eq!(result.snapshot.revision, "1");
    assert_eq!(result.assessment.outcome(), &CheckOutcome::Findings);
    assert_eq!(result.assessment.findings().len(), 2);
    let profile = result.profile.complete_value().unwrap();
    assert_eq!(profile.observed_partition_count, 2);
    assert_eq!(profile.measured_bytes, 1_048_704);
    assert_eq!(profile.tiny_partition_count, 1);
    assert_eq!(
        profile.largest_partition_byte_share(),
        Some(ratio(1_048_576, 1_048_704))
    );
}
