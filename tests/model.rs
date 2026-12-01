use std::collections::BTreeMap;

use lakevitals::model::*;

fn unavailable(reason: UnavailableReason) -> UnavailableMetadata {
    UnavailableMetadata {
        reason,
        detail: "Synthetic fixture did not provide this metadata".into(),
    }
}

fn identity() -> SnapshotIdentity {
    SnapshotIdentity {
        table: TableIdentity {
            id: "synthetic.orders".into(),
            format: TableFormat::Delta,
            location: None,
        },
        revision: "42".into(),
        collected_at: UnixMillis(1_000),
        adapter: AdapterIdentity {
            name: "synthetic".into(),
            version: "1".into(),
        },
    }
}

fn context() -> CheckContext {
    CheckContext {
        rule_id: "layout.small-files".into(),
        rule_version: "1".into(),
        policy: PolicyReference {
            id: "test-policy".into(),
            revision: "effective-policy-1".into(),
        },
    }
}

fn evidence(value: Metadata<MetricValue>) -> Evidence {
    Evidence {
        metric: "small_file_count".into(),
        value,
        provenance: "synthetic active file inventory".into(),
    }
}

fn finding() -> Finding {
    Finding {
        severity: Severity::Warning,
        observation: "Two active files fall below the configured size threshold".into(),
        thresholds: vec![Threshold {
            metric: "file_size_bytes".into(),
            comparison: Comparison::LessThan,
            value: MetricValue::Bytes(1_024),
        }],
        likely_impact: "Small files may increase file-planning overhead".into(),
        recommendation: "Review write batching and compaction suitability".into(),
        limitations: vec!["Query latency was not measured".into()],
    }
}

#[test]
fn empty_inventory_is_known_while_missing_inventory_has_no_value() {
    let snapshot = NormalizedSnapshot::new(
        identity(),
        TableMetadata {
            schema: Metadata::Complete(vec![SchemaField {
                name: "id".into(),
                data_type: DataType::Int64,
                nullable: false,
            }]),
            partition_columns: Metadata::Complete(vec![]),
            active_files: Metadata::Complete(vec![]),
            last_commit: Metadata::Unavailable(unavailable(UnavailableReason::Missing)),
        },
    );

    assert_eq!(snapshot.model_version(), MODEL_VERSION);
    assert_eq!(snapshot.identity.revision, "42");
    assert_eq!(snapshot.identity.collected_at, UnixMillis(1_000));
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
    assert_eq!(snapshot.metadata.last_commit.complete_value(), None);

    let missing: Metadata<Vec<ActiveFile>> =
        Metadata::Unavailable(unavailable(UnavailableReason::Inaccessible));
    assert_eq!(missing.coverage(), Coverage::Unavailable);
    assert_eq!(missing.collected_value(), None);
}

#[test]
fn a_partial_inventory_never_exposes_itself_as_complete() {
    let inventory = Metadata::Partial {
        value: vec![ActiveFile {
            path: "part-000.parquet".into(),
            size_bytes: Metadata::Complete(0),
            partition_values: Metadata::Complete(BTreeMap::new()),
            physical_record_count: Metadata::Unavailable(unavailable(UnavailableReason::Missing)),
        }],
        reason: "One active file was omitted by this synthetic adapter".into(),
    };

    assert_eq!(inventory.coverage(), Coverage::Partial);
    assert_eq!(inventory.complete_value(), None);
    let files = inventory.collected_value().unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].size_bytes.complete_value(), Some(&0));
    assert_eq!(files[0].physical_record_count.collected_value(), None);
}

#[test]
fn null_partitions_and_missing_partition_values_are_distinct() {
    let partitions: PartitionValues = BTreeMap::from([
        ("country".into(), Some("IN".into())),
        ("event_date".into(), None),
    ]);
    let values = Metadata::Complete(partitions);
    let collected = values.complete_value().unwrap();

    assert_eq!(collected.get("country"), Some(&Some("IN".into())));
    assert_eq!(collected.get("event_date"), Some(&None));
    assert_eq!(collected.get("uncollected_column"), None);
}

#[test]
fn nested_schema_preserves_field_and_element_nullability() {
    let schema = SchemaField {
        name: "items".into(),
        data_type: DataType::List {
            element: Box::new(DataType::Struct(vec![SchemaField {
                name: "amount".into(),
                data_type: DataType::Decimal {
                    precision: 18,
                    scale: 2,
                },
                nullable: false,
            }])),
            element_nullable: true,
        },
        nullable: false,
    };

    let mut changed = schema.clone();
    if let DataType::List {
        element_nullable, ..
    } = &mut changed.data_type
    {
        *element_nullable = false;
    }
    assert_ne!(schema, changed);
}

#[test]
fn known_zero_can_pass_without_being_confused_with_missing_data() {
    let check = CheckAssessment::completed(
        context(),
        vec![evidence(Metadata::Complete(MetricValue::Count(0)))],
        vec![],
    )
    .unwrap();

    assert_eq!(check.outcome(), &CheckOutcome::Passed);
    assert!(check.findings().is_empty());
    assert_eq!(
        check.evidence()[0].value.complete_value(),
        Some(&MetricValue::Count(0))
    );
    assert_eq!(check.context().policy.revision, "effective-policy-1");
}

#[test]
fn absent_and_partial_evidence_cannot_create_a_completed_result() {
    assert_eq!(
        CheckAssessment::completed(context(), vec![], vec![]),
        Err(ContractError::MissingEvidence)
    );
    for reason in [
        UnavailableReason::NotCollected,
        UnavailableReason::Missing,
        UnavailableReason::Unsupported,
        UnavailableReason::Inaccessible,
    ] {
        let measurements = vec![
            evidence(Metadata::Complete(MetricValue::Count(0))),
            evidence(Metadata::Unavailable(unavailable(reason))),
        ];
        assert_eq!(
            CheckAssessment::completed(context(), measurements, vec![]),
            Err(ContractError::IncompleteEvidence)
        );
    }
    let partial = evidence(Metadata::Partial {
        value: MetricValue::Count(2),
        reason: "Only half of the active inventory was collected".into(),
    });
    assert_eq!(
        CheckAssessment::completed(context(), vec![partial], vec![finding()]),
        Err(ContractError::IncompleteEvidence)
    );
}

#[test]
fn completed_findings_retain_evidence_units_thresholds_and_limits() {
    let check = CheckAssessment::completed(
        context(),
        vec![evidence(Metadata::Complete(MetricValue::Count(2)))],
        vec![finding()],
    )
    .unwrap();

    assert_eq!(check.outcome(), &CheckOutcome::Findings);
    assert_eq!(
        check.evidence()[0].value.complete_value(),
        Some(&MetricValue::Count(2))
    );
    let result = &check.findings()[0];
    assert_eq!(result.severity, Severity::Warning);
    assert_eq!(result.thresholds[0].comparison, Comparison::LessThan);
    assert_eq!(result.thresholds[0].value, MetricValue::Bytes(1_024));
    assert_eq!(result.limitations, ["Query latency was not measured"]);
}

#[test]
fn partial_checks_never_become_passes_with_or_without_findings() {
    for findings in [vec![], vec![finding()]] {
        let expected_count = findings.len();
        let check = CheckAssessment::partial(
            context(),
            vec![evidence(Metadata::Partial {
                value: MetricValue::Count(2),
                reason: "Only one partition was collected".into(),
            })],
            findings,
            "The remaining partitions could not be assessed".into(),
        )
        .unwrap();

        assert!(matches!(check.outcome(), CheckOutcome::Partial { .. }));
        assert_eq!(check.findings().len(), expected_count);
        assert_eq!(check.evidence()[0].value.coverage(), Coverage::Partial);
    }
}

#[test]
fn partial_checks_require_a_reason_and_some_collected_evidence() {
    assert_eq!(
        CheckAssessment::partial(
            context(),
            vec![evidence(Metadata::Complete(MetricValue::Count(0)))],
            vec![],
            " \n ".into(),
        ),
        Err(ContractError::MissingReason)
    );
    for measurements in [
        vec![],
        vec![evidence(Metadata::Unavailable(unavailable(
            UnavailableReason::Missing,
        )))],
    ] {
        assert_eq!(
            CheckAssessment::partial(
                context(),
                measurements,
                vec![],
                "Incomplete inventory".into()
            ),
            Err(ContractError::MissingEvidence)
        );
    }
}

#[test]
fn unsupported_checks_are_explicitly_not_assessed() {
    let reason = unavailable(UnavailableReason::Unsupported);
    let check = CheckAssessment::not_assessed(context(), reason.clone()).unwrap();

    assert_eq!(check.outcome(), &CheckOutcome::NotAssessed(reason));
    assert!(check.evidence().is_empty());
    assert!(check.findings().is_empty());
    assert_eq!(
        CheckAssessment::not_assessed(
            context(),
            UnavailableMetadata {
                reason: UnavailableReason::Missing,
                detail: "".into()
            },
        ),
        Err(ContractError::MissingReason)
    );
}

#[test]
fn source_failures_preserve_error_categories_without_fabricated_snapshots() {
    for kind in [
        ScanErrorKind::AccessDenied,
        ScanErrorKind::NotFound,
        ScanErrorKind::InvalidTable,
        ScanErrorKind::UnsupportedFeature,
        ScanErrorKind::Io,
    ] {
        let error = ScanError {
            kind,
            message: "Sanitized synthetic diagnostic".into(),
        };
        let check = CheckAssessment::failed(context(), error.clone());
        assert_eq!(check.outcome(), &CheckOutcome::Error(error.clone()));
        assert!(check.evidence().is_empty());
        assert!(check.findings().is_empty());

        let table = TableAssessment::Failed {
            table: identity().table,
            error,
        };
        assert!(matches!(table, TableAssessment::Failed { error, .. } if error.kind == kind));
    }
}
