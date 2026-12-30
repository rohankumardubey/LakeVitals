use lakevitals::{
    diagnostics::DiagnosticDetails,
    model::{CheckOutcome, Comparison, Metadata, MetricValue, UnixMillis},
};

use super::diagnostic_snapshots::{snapshot, with_partitions};
use super::support::{Basis, assert_outcomes, checks, evidence, policies, ratio};

#[test]
fn selected_rules_agree_with_independent_measurements_at_policy_boundaries() {
    let policies = policies(Basis::Files);
    let mut source = with_partitions(
        "thresholds",
        [("a", 99), ("b", 100), ("c", 100), ("c", 101)],
        3_800,
    );
    source.identity.collected_at = UnixMillis(9_000);
    source.identity.revision = "boundary-revision".into();

    let result = checks(&policies, &source);
    assert_outcomes(
        &result,
        [
            CheckOutcome::Findings,
            CheckOutcome::Passed,
            CheckOutcome::Findings,
        ],
    );
    let [small, recency, partitions] = &result;
    assert_eq!(
        small.assessment().context(),
        &policies.small_files().unwrap().context()
    );
    assert_eq!(
        recency.assessment().context(),
        &policies.recency().unwrap().context()
    );
    assert_eq!(
        partitions.assessment().context(),
        &policies.partitions().unwrap().context()
    );

    assert_eq!(
        evidence(small, "small_file_count").value,
        Metadata::Complete(MetricValue::Count(1))
    );
    assert_eq!(
        evidence(small, "small_file_count_share").value,
        Metadata::Complete(ratio(1, 4).into())
    );
    assert_eq!(
        evidence(partitions, "tiny_partition_count").value,
        Metadata::Complete(MetricValue::Count(1))
    );
    assert_eq!(
        evidence(partitions, "tiny_partition_share").value,
        Metadata::Complete(ratio(1, 3).into())
    );
    assert_eq!(
        evidence(partitions, "largest_partition_file_share").value,
        Metadata::Complete(ratio(2, 4).into())
    );
    assert_eq!(
        evidence(partitions, "measured_bytes").value,
        Metadata::Complete(MetricValue::Bytes(400))
    );
    assert_eq!(partitions.assessment().findings().len(), 2);
    assert_eq!(
        evidence(recency, "commit_age_millis").value,
        Metadata::Complete(MetricValue::DurationMillis(1_200))
    );
    assert_eq!(
        evidence(recency, "commit_timestamp").provenance,
        "synthetic commit timestamp"
    );
    assert_eq!(
        recency.details(),
        Some(&DiagnosticDetails::Recency {
            age_millis: Metadata::Complete(1_200)
        })
    );

    // At 100 bytes a file or partition is outside the tiny population. Four
    // equally populated partitions also bring the largest file share below 1/2.
    let mut neighbor = snapshot("neighbor", &[100, 100, 100, 101], 3_801);
    assert_outcomes(
        &checks(&policies, &neighbor),
        [
            CheckOutcome::Passed,
            CheckOutcome::Passed,
            CheckOutcome::Passed,
        ],
    );
    if let Metadata::Complete(commit) = &mut neighbor.metadata.last_commit {
        commit.timestamp = UnixMillis(3_799);
    }
    let result = checks(&policies, &neighbor);
    assert_outcomes(
        &result,
        [
            CheckOutcome::Passed,
            CheckOutcome::Findings,
            CheckOutcome::Passed,
        ],
    );
    assert_eq!(
        evidence(&result[1], "commit_age_millis").value,
        Metadata::Complete(MetricValue::DurationMillis(1_201))
    );
    let deadline = &result[1].assessment().findings()[0].thresholds[0];
    assert_eq!(
        (
            deadline.metric.as_str(),
            deadline.comparison,
            &deadline.value
        ),
        (
            "commit_age_millis",
            Comparison::GreaterThan,
            &MetricValue::DurationMillis(1_200)
        )
    );
}

#[test]
fn empty_zero_and_unavailable_inventories_keep_distinct_coverage() {
    let policies = policies(Basis::Bytes);
    let empty = checks(&policies, &snapshot("empty", &[], 3_900));
    assert_eq!(empty[0].assessment().outcome(), &CheckOutcome::Passed);
    assert_eq!(empty[1].assessment().outcome(), &CheckOutcome::Passed);
    assert!(matches!(
        empty[2].assessment().outcome(),
        CheckOutcome::NotAssessed(_)
    ));
    assert!(
        matches!(empty[0].details(), Some(DiagnosticDetails::SmallFiles(Metadata::Complete(profile)))
            if profile.observed_file_count == 0 && profile.measured_byte_share().is_none())
    );
    assert!(
        matches!(empty[2].details(), Some(DiagnosticDetails::Partitions(Metadata::Complete(profile)))
            if profile.observed_partition_count == 0 && profile.byte_distribution.is_none())
    );

    let zero = checks(&policies, &snapshot("zero-byte", &[0, 0], 3_900));
    assert!(matches!(
        zero[0].assessment().outcome(),
        CheckOutcome::NotAssessed(_)
    ));
    assert_eq!(zero[1].assessment().outcome(), &CheckOutcome::Passed);
    assert!(matches!(
        zero[2].assessment().outcome(),
        CheckOutcome::NotAssessed(_)
    ));
    assert!(
        matches!(zero[0].details(), Some(DiagnosticDetails::SmallFiles(Metadata::Complete(profile)))
            if profile.measured_bytes == 0 && profile.measured_file_count == 2 && profile.measured_byte_share().is_none())
    );
    assert!(
        matches!(zero[2].details(), Some(DiagnosticDetails::Partitions(Metadata::Complete(profile)))
            if profile.fully_sized_partition_count == 2 && profile.tiny_partition_count == 2
                && profile.largest_partition_byte_share().is_none())
    );
    for check in [&zero[0], &zero[2]] {
        assert!(check.assessment().evidence().is_empty());
        assert!(check.assessment().findings().is_empty());
    }

    let mut source = snapshot("inaccessible-inventory", &[0, 0], 3_900);
    source.metadata.active_files =
        super::metadata::unavailable(lakevitals::model::UnavailableReason::Inaccessible);
    let unknown = checks(&policies, &source);
    assert_eq!(unknown[1].assessment().outcome(), &CheckOutcome::Passed);
    assert!(matches!(
        unknown[0].details(),
        Some(DiagnosticDetails::SmallFiles(Metadata::Unavailable(_)))
    ));
    assert!(matches!(
        unknown[2].details(),
        Some(DiagnosticDetails::Partitions(Metadata::Unavailable(_)))
    ));
}
