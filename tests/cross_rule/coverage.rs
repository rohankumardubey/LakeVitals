use lakevitals::{
    diagnostics::DiagnosticDetails,
    model::{
        CheckOutcome, Metadata, MetricValue, UnavailableMetadata, UnavailableReason, UnixMillis,
    },
};

use super::diagnostic_snapshots::{snapshot, with_partitions};
use super::support::{Basis, assert_outcomes, checks, evidence, policies};

#[test]
fn unavailable_inputs_stop_only_the_rules_that_need_them() {
    let policies = policies(Basis::Files);
    let healthy = snapshot("isolated-inputs", &[100, 100, 100, 101], 3_900);
    for reason in [
        UnavailableReason::NotCollected,
        UnavailableReason::Missing,
        UnavailableReason::Unsupported,
        UnavailableReason::Inaccessible,
    ] {
        let unavailable = UnavailableMetadata {
            reason,
            detail: "Synthetic adapter coverage detail".into(),
        };
        let unassessed = CheckOutcome::NotAssessed(unavailable.clone());

        let mut source = healthy.clone();
        source.metadata.last_commit = Metadata::Unavailable(unavailable.clone());
        assert_outcomes(
            &checks(&policies, &source),
            [
                CheckOutcome::Passed,
                unassessed.clone(),
                CheckOutcome::Passed,
            ],
        );

        let mut source = healthy.clone();
        source.metadata.partition_columns = Metadata::Unavailable(unavailable.clone());
        assert_outcomes(
            &checks(&policies, &source),
            [
                CheckOutcome::Passed,
                CheckOutcome::Passed,
                unassessed.clone(),
            ],
        );

        let mut source = healthy.clone();
        source.metadata.active_files = Metadata::Unavailable(unavailable);
        assert_outcomes(
            &checks(&policies, &source),
            [unassessed.clone(), CheckOutcome::Passed, unassessed],
        );
    }
}

#[test]
fn missing_size_and_partial_inventory_preserve_measured_subset_and_overdue_evidence() {
    let policies = policies(Basis::Files);
    let mut source = snapshot("sized-subset", &[100, 100, 100, 101], 3_799);
    let Metadata::Complete(files) = &mut source.metadata.active_files else {
        panic!("fixture inventory is complete");
    };
    files[1].size_bytes = super::metadata::unavailable(UnavailableReason::Missing);
    let observed = files.clone();
    let partial_inventory_reason = "Synthetic adapter returned only a subset";

    for inventory in [
        Metadata::Complete(observed.clone()),
        Metadata::Partial {
            value: observed,
            reason: partial_inventory_reason.into(),
        },
    ] {
        let inventory_is_partial = matches!(inventory, Metadata::Partial { .. });
        source.metadata.active_files = inventory;
        let [small, recency, partitions] = checks(&policies, &source);
        for check in [&small, &partitions] {
            assert!(
                matches!(check.assessment().outcome(), CheckOutcome::Partial { reason }
                if !inventory_is_partial || reason.contains(partial_inventory_reason))
            );
            assert!(check.assessment().findings().is_empty());
            assert!(matches!(
                evidence(check, "measured_file_count").value,
                Metadata::Partial {
                    value: MetricValue::Count(3),
                    ..
                }
            ));
            assert!(matches!(
                evidence(check, "measured_bytes").value,
                Metadata::Partial {
                    value: MetricValue::Bytes(301),
                    ..
                }
            ));
        }
        assert_eq!(recency.assessment().outcome(), &CheckOutcome::Findings);
        assert_eq!(
            evidence(&recency, "commit_age_millis").value,
            Metadata::Complete(MetricValue::DurationMillis(1_201))
        );
    }
}

#[test]
fn partial_commit_retains_its_reason_and_provenance_alongside_complete_layout_findings() {
    let policies = policies(Basis::Files);
    let mut source = with_partitions(
        "partial-time",
        [("a", 99), ("b", 100), ("c", 100), ("c", 101)],
        3_799,
    );
    let reason = "Synthetic revision timestamp is only partially observed".to_owned();
    let commit = source
        .metadata
        .last_commit
        .complete_value()
        .unwrap()
        .clone();
    source.metadata.last_commit = Metadata::Partial {
        value: commit,
        reason: reason.clone(),
    };
    let result = checks(&policies, &source);
    assert_outcomes(
        &result,
        [
            CheckOutcome::Findings,
            CheckOutcome::Partial {
                reason: reason.clone(),
            },
            CheckOutcome::Findings,
        ],
    );
    let recency = &result[1];
    assert!(recency.assessment().findings().is_empty());
    let timestamp = evidence(recency, "commit_timestamp");
    assert_eq!(timestamp.provenance, "synthetic commit timestamp");
    assert_eq!(
        timestamp.value,
        Metadata::Partial {
            value: MetricValue::Timestamp(UnixMillis(3_799)),
            reason,
        }
    );
    assert!(matches!(
        recency.details(),
        Some(DiagnosticDetails::Recency {
            age_millis: Metadata::Unavailable(_)
        })
    ));
    assert!(
        !recency
            .assessment()
            .evidence()
            .iter()
            .any(|item| item.metric == "commit_age_millis")
    );
}
