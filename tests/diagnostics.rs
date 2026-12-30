use std::path::Path;

use lakevitals::{
    checks::{partitions::evaluate_partitions, small_files::evaluate_small_files},
    config::{ConfigError, ScanConfig},
    diagnostics::{DiagnosticDetails, DiagnosticInput, DiagnosticRunner, RulePolicies},
    model::{
        CheckOutcome, CommitTimestamp, ContractError, DiagnosticError, DiagnosticErrorKind,
        MODEL_VERSION, Metadata, NormalizedSnapshot, ScanError, ScanErrorKind, TableAssessment,
        UnavailableMetadata, UnavailableReason, UnixMillis,
    },
};

#[path = "support/metadata.rs"]
mod metadata;

const SAMPLE: &str = include_str!("../lakevitals.example.json");
const TIME: UnixMillis = UnixMillis(5_000);
const RULES: [&str; 3] = ["layout.small-files", "updates.recency", "layout.partitions"];

fn config(input: &str) -> Result<ScanConfig, ConfigError> {
    ScanConfig::from_json(input, Path::new(env!("CARGO_MANIFEST_DIR")))
}

fn snapshot(sizes: &[u64], commit_millis: i64) -> NormalizedSnapshot {
    let mut snapshot = metadata::snapshot(sizes);
    snapshot.metadata.partition_columns = Metadata::Complete(vec!["region".into()]);
    if let Metadata::Complete(files) = &mut snapshot.metadata.active_files {
        for (index, file) in files.iter_mut().enumerate() {
            file.partition_values =
                Metadata::Complete([("region".into(), Some(index.to_string()))].into());
        }
    }
    snapshot.metadata.last_commit = Metadata::Complete(CommitTimestamp {
        timestamp: UnixMillis(commit_millis),
        provenance: "synthetic commit timestamp".into(),
    });
    snapshot
}

#[test]
fn configured_rules_share_a_snapshot_and_keep_assessments_and_typed_details() {
    let config = config(SAMPLE).unwrap();
    let policies = config.rules();
    let mut source = snapshot(&[128, 1_048_576], 4_900);
    source.identity.collected_at = UnixMillis(7_000);
    let runner = DiagnosticRunner::new(policies, TIME);
    let run = runner.run([DiagnosticInput::Loaded(&source)]);
    assert_eq!(run, runner.run([DiagnosticInput::Loaded(&source)]));
    assert_eq!(run.model_version(), MODEL_VERSION);
    assert_eq!(run.assessed_at, TIME);
    assert_eq!(run.tool_version(), env!("CARGO_PKG_VERSION"));

    let [TableAssessment::Assessed { snapshot, checks }] = run.tables.as_slice() else {
        panic!("one loaded table expected");
    };
    assert_eq!(snapshot, &source.identity);
    let [small_files, recency, partitions] = checks.as_slice() else {
        panic!("three selected checks expected");
    };
    assert_eq!(
        checks
            .iter()
            .map(|run| run.assessment().context().rule_id.as_str())
            .collect::<Vec<_>>(),
        RULES
    );

    let standalone = evaluate_small_files(&source, policies.small_files().unwrap()).unwrap();
    assert_eq!(small_files.assessment(), &standalone.assessment);
    assert_eq!(
        small_files.details(),
        Some(&DiagnosticDetails::SmallFiles(standalone.profile))
    );
    assert_eq!(small_files.assessment().outcome(), &CheckOutcome::Findings);
    assert_eq!(
        recency.assessment().context(),
        &policies.recency().unwrap().context()
    );
    assert_eq!(recency.assessment().outcome(), &CheckOutcome::Passed);
    assert_eq!(
        recency.details(),
        Some(&DiagnosticDetails::Recency {
            age_millis: Metadata::Complete(100)
        })
    );
    let standalone = evaluate_partitions(&source, policies.partitions().unwrap()).unwrap();
    assert_eq!(partitions.assessment(), &standalone.assessment);
    assert_eq!(
        partitions.details(),
        Some(&DiagnosticDetails::Partitions(standalone.profile))
    );
    assert_eq!(partitions.assessment().findings().len(), 2);
}

#[test]
fn selected_rules_keep_partial_profiles_and_unavailable_reasons() {
    let config = config(SAMPLE).unwrap();
    let runner = DiagnosticRunner::new(config.rules(), TIME);
    let mut source = snapshot(&[128, 1_048_576], 4_900);
    if let Metadata::Complete(files) = &mut source.metadata.active_files {
        files[1].size_bytes = metadata::unavailable(UnavailableReason::Missing);
    }
    let unavailable = UnavailableMetadata {
        reason: UnavailableReason::Unsupported,
        detail: "Adapter cannot read commit timestamps".into(),
    };
    source.metadata.last_commit = Metadata::Unavailable(unavailable.clone());
    let TableAssessment::Assessed { checks, .. } = runner.evaluate_snapshot(&source) else {
        panic!("a partial snapshot was loaded");
    };
    assert!(
        matches!(checks[0].details(), Some(DiagnosticDetails::SmallFiles(Metadata::Partial { value, .. })) if value.measured_file_count == 1)
    );
    assert_eq!(
        checks[1].assessment().outcome(),
        &CheckOutcome::NotAssessed(unavailable.clone())
    );
    assert_eq!(
        checks[1].details(),
        Some(&DiagnosticDetails::Recency {
            age_millis: Metadata::Unavailable(unavailable)
        })
    );
    assert!(
        matches!(checks[2].details(), Some(DiagnosticDetails::Partitions(Metadata::Partial { value, .. })) if value.fully_sized_partition_count == 1)
    );
    for index in [0, 2] {
        assert!(matches!(
            checks[index].assessment().outcome(),
            CheckOutcome::Partial { .. }
        ));
        assert!(!checks[index].assessment().evidence().is_empty());
        assert!(checks[index].assessment().findings().is_empty());
    }

    source.metadata.partition_columns = Metadata::Complete(vec![]);
    let TableAssessment::Assessed { checks, .. } = runner.evaluate_snapshot(&source) else {
        panic!("an unpartitioned snapshot was loaded");
    };
    assert!(
        matches!(checks[2].assessment().outcome(), CheckOutcome::NotAssessed(reason) if reason.detail.contains("unpartitioned"))
    );
}

#[test]
fn an_arithmetic_failure_cannot_erase_an_unrelated_passing_rule() {
    let config = config(SAMPLE).unwrap();
    let source = snapshot(&[u64::MAX, 1], 4_900);
    let TableAssessment::Assessed { checks, .. } =
        DiagnosticRunner::new(config.rules(), TIME).evaluate_snapshot(&source)
    else {
        panic!("an inventory snapshot was loaded");
    };
    for index in [0, 2] {
        let error = DiagnosticError::ByteCountOverflow;
        assert_eq!(
            checks[index].assessment().outcome(),
            &CheckOutcome::Error(error)
        );
        assert_eq!(error.kind(), DiagnosticErrorKind::Arithmetic);
        assert!(checks[index].assessment().evidence().is_empty());
        assert!(checks[index].assessment().findings().is_empty());
        assert!(checks[index].details().is_none());
    }
    assert_eq!(
        checks[0].assessment().context(),
        &config.rules().small_files().unwrap().context()
    );
    assert_eq!(checks[1].assessment().outcome(), &CheckOutcome::Passed);
    assert_eq!(
        checks[2].assessment().context(),
        &config.rules().partitions().unwrap().context()
    );
}

#[test]
fn invalid_input_and_evaluation_contract_failures_have_safe_diagnostics() {
    let config = config(SAMPLE).unwrap();
    let runner = DiagnosticRunner::new(config.rules(), TIME);
    let mut source = snapshot(&[128, 1_048_576], 5_001);
    let TableAssessment::Assessed { checks, .. } = runner.evaluate_snapshot(&source) else {
        panic!("snapshot expected");
    };
    let error = DiagnosticError::FutureCommit { ahead_millis: 1 };
    assert_eq!(
        checks[1].assessment().outcome(),
        &CheckOutcome::Error(error)
    );
    assert_eq!(
        checks[1].assessment().context(),
        &config.rules().recency().unwrap().context()
    );
    assert_eq!(error.kind(), DiagnosticErrorKind::InvalidInput);
    assert_eq!(checks[2].assessment().outcome(), &CheckOutcome::Findings);

    // The duplicate path stays out of diagnostic messages.
    const PRIVATE_PATH: &str = "synthetic-private-table.parquet";
    if let Metadata::Complete(files) = &mut source.metadata.active_files {
        for file in files {
            file.path = PRIVATE_PATH.into();
        }
    }
    source.metadata.last_commit = Metadata::Unavailable(UnavailableMetadata {
        reason: UnavailableReason::Missing,
        detail: String::new(),
    });
    let TableAssessment::Assessed { checks, .. } = runner.evaluate_snapshot(&source) else {
        panic!("snapshot expected");
    };
    assert_eq!(
        checks[1].assessment().outcome(),
        &CheckOutcome::Error(DiagnosticError::Contract(ContractError::MissingReason))
    );
    assert_eq!(
        DiagnosticError::Contract(ContractError::MissingReason).kind(),
        DiagnosticErrorKind::Evaluation
    );
    for index in [0, 2] {
        let CheckOutcome::Error(error) = checks[index].assessment().outcome() else {
            panic!("duplicate path should fail the layout rule")
        };
        assert_eq!(*error, DiagnosticError::DuplicateActivePath);
        assert_eq!(error.kind(), DiagnosticErrorKind::InvalidInput);
        assert!(!error.to_string().contains(PRIVATE_PATH));
        assert!(!format!("{error:?}").contains(PRIVATE_PATH));
    }

    let mut source = snapshot(&[128, 1_048_576], 4_900);
    if let Metadata::Complete(files) = &mut source.metadata.active_files {
        files[0].partition_values = Metadata::Complete(Default::default());
    }
    let TableAssessment::Assessed { checks, .. } = runner.evaluate_snapshot(&source) else {
        panic!("snapshot expected");
    };
    assert_eq!(
        checks[2].assessment().outcome(),
        &CheckOutcome::Error(DiagnosticError::PartitionKeysMismatch)
    );
    assert_eq!(checks[0].assessment().outcome(), &CheckOutcome::Findings);
}

#[test]
fn a_source_failure_preserves_only_selected_skips_and_keeps_table_order() {
    let mut value: serde_json::Value = serde_json::from_str(SAMPLE).unwrap();
    value["rules"]
        .as_object_mut()
        .unwrap()
        .remove("small_files");
    let config = config(&value.to_string()).unwrap();
    let runner = DiagnosticRunner::new(config.rules(), TIME);
    let first = snapshot(&[128, 1_048_576], 4_900);
    let mut last = snapshot(&[100, 200], 4_800);
    last.identity.table.id = "synthetic.last".into();
    let mut missing = last.identity.table.clone();
    missing.id = "synthetic.missing".into();
    let error = ScanError {
        kind: ScanErrorKind::AccessDenied,
        message: "Synthetic source access denied".into(),
    };
    let run = runner.run([
        DiagnosticInput::Loaded(&first),
        DiagnosticInput::SourceFailed {
            table: missing.clone(),
            error: error.clone(),
        },
        DiagnosticInput::Loaded(&last),
    ]);
    let [
        TableAssessment::Assessed {
            snapshot: first_identity,
            checks: first_checks,
        },
        TableAssessment::Failed {
            table,
            error: actual_error,
            skipped_checks,
        },
        TableAssessment::Assessed {
            snapshot: last_identity,
            checks: last_checks,
        },
    ] = run.tables.as_slice()
    else {
        panic!("loaded, failed and loaded outcomes expected in request order")
    };
    assert_eq!(first_identity, &first.identity);
    assert_eq!((table, actual_error), (&missing, &error));
    assert_eq!(last_identity, &last.identity);
    assert_eq!(
        skipped_checks,
        &[
            config.rules().recency().unwrap().context(),
            config.rules().partitions().unwrap().context(),
        ]
    );
    for checks in [first_checks, last_checks] {
        assert_eq!(
            checks
                .iter()
                .map(|check| check.assessment().context())
                .collect::<Vec<_>>(),
            skipped_checks.iter().collect::<Vec<_>>()
        );
    }
    assert_eq!(
        first_checks[0].details(),
        Some(&DiagnosticDetails::Recency {
            age_millis: Metadata::Complete(100)
        })
    );
    assert_eq!(
        last_checks[0].details(),
        Some(&DiagnosticDetails::Recency {
            age_millis: Metadata::Complete(200)
        })
    );
}

#[test]
fn invalid_config_never_yields_runnable_policies_and_empty_programmatic_selection_stays_empty() {
    let mut value: serde_json::Value = serde_json::from_str(SAMPLE).unwrap();
    value["rules"]["recency"]["expected_cadence_millis"] = serde_json::json!(0);
    assert!(matches!(
        config(&value.to_string()),
        Err(ConfigError::Invalid {
            field: "rules.recency.expected_cadence_millis",
            ..
        })
    ));

    let policies = RulePolicies::default();
    let runner = DiagnosticRunner::new(&policies, TIME);
    assert!(runner.run([]).tables.is_empty());
    let source = snapshot(&[128, 1_048_576], 4_900);
    let run = runner.run([DiagnosticInput::Loaded(&source)]);
    assert!(
        matches!(run.tables.as_slice(), [TableAssessment::Assessed { checks, .. }] if checks.is_empty())
    );
}
