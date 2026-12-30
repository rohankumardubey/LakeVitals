use std::path::Path;

use lakevitals::{
    config::ScanConfig,
    diagnostics::{DiagnosticDetails, DiagnosticInput, DiagnosticRunner, RulePolicies},
    model::{
        CheckAssessment, CheckContext, CheckOutcome, CommitTimestamp, Evidence, Finding, Metadata,
        MetricValue, NormalizedSnapshot, PolicyReference, ScanAssessment, ScanError, ScanErrorKind,
        Severity, TableAssessment, UnavailableReason, UnixMillis,
    },
    summary::{AssessmentSummary, CheckCounts, FindingPosition, TableCounts},
};

#[path = "support/metadata.rs"]
mod metadata;

const SAMPLE: &str = include_str!("../lakevitals.example.json");
const TIME: UnixMillis = UnixMillis(5_000);

fn config(input: &str) -> ScanConfig {
    ScanConfig::from_json(input, Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn snapshot(id: &str, sizes: &[u64], commit_millis: i64) -> NormalizedSnapshot {
    let mut snapshot = metadata::snapshot(sizes);
    snapshot.identity.table.id = id.into();
    snapshot.metadata.last_commit = Metadata::Complete(CommitTimestamp {
        timestamp: UnixMillis(commit_millis),
        provenance: "synthetic commit timestamp".into(),
    });
    snapshot.metadata.partition_columns = Metadata::Complete(vec!["region".into()]);
    if let Metadata::Complete(files) = &mut snapshot.metadata.active_files {
        for (index, file) in files.iter_mut().enumerate() {
            file.partition_values =
                Metadata::Complete([("region".into(), Some(index.to_string()))].into());
        }
    }
    snapshot
}

fn failure(table: &NormalizedSnapshot) -> DiagnosticInput<'_> {
    DiagnosticInput::SourceFailed {
        table: table.identity.table.clone(),
        error: ScanError {
            kind: ScanErrorKind::AccessDenied,
            message: "Synthetic source access denied".into(),
        },
    }
}

#[test]
fn mixed_runner_outcomes_have_independent_counts_and_keep_incomplete_details() {
    let config = config(SAMPLE);
    let runner = DiagnosticRunner::new(config.rules(), TIME);
    let loaded = snapshot("loaded", &[128, 1_048_576], 4_900);
    let mut incomplete = snapshot("incomplete", &[128, 4_096], 5_001);
    incomplete.metadata.partition_columns = Metadata::Complete(vec![]);
    if let Metadata::Complete(files) = &mut incomplete.metadata.active_files {
        files[1].size_bytes = metadata::unavailable(UnavailableReason::Missing);
    }
    let unavailable = snapshot("source-failed", &[], 0);
    let run = runner.run([
        DiagnosticInput::Loaded(&loaded),
        failure(&unavailable),
        DiagnosticInput::Loaded(&incomplete),
    ]);
    let summary = AssessmentSummary::from_run(&run);
    assert_eq!(
        summary.table_counts(),
        TableCounts {
            loaded: 2,
            failed: 1,
            loaded_without_selected_checks: 0,
            with_completed_checks: 1,
        }
    );
    assert_eq!(summary.table_counts().requested(), 3);
    let counts = summary.check_counts();
    assert_eq!(
        counts,
        CheckCounts {
            passed: 1,
            with_findings: 2,
            partial: 1,
            not_assessed: 1,
            errors: 1,
            skipped_source_failure: 3,
        }
    );
    assert_eq!(counts.selected(), 9);
    assert_eq!(counts.on_loaded_tables(), 6);
    assert_eq!(counts.completed(), 3);

    let findings = summary.prioritized_findings();
    assert_eq!(
        findings
            .iter()
            .map(|item| item.assessment.context().rule_id.as_str())
            .collect::<Vec<_>>(),
        [
            "layout.partitions",
            "layout.partitions",
            "layout.small-files"
        ]
    );
    assert!(std::ptr::eq(summary.run(), &run));
    let TableAssessment::Failed {
        error,
        skipped_checks,
        ..
    } = &summary.run().tables[1]
    else {
        panic!("source failure should be inspectable");
    };
    assert_eq!(error.kind, ScanErrorKind::AccessDenied);
    assert_eq!(skipped_checks.len(), 3);
    let TableAssessment::Assessed { checks, .. } = &summary.run().tables[2] else {
        panic!("incomplete table should be inspectable");
    };
    assert!(
        matches!(checks[0].assessment().outcome(), CheckOutcome::Partial { reason } if !reason.is_empty())
    );
    assert!(!checks[0].assessment().evidence().is_empty());
    assert!(matches!(
        checks[0].details(),
        Some(DiagnosticDetails::SmallFiles(Metadata::Partial { .. }))
    ));
    assert!(matches!(
        checks[1].assessment().outcome(),
        CheckOutcome::Error(_)
    ));
    assert!(
        matches!(checks[2].assessment().outcome(), CheckOutcome::NotAssessed(reason) if reason.detail.contains("unpartitioned"))
    );

    // Both supported assessment representations keep the same counts and ranks.
    let bare = ScanAssessment::new(
        run.assessed_at,
        run.tables
            .iter()
            .map(|table| match table {
                TableAssessment::Assessed { snapshot, checks } => TableAssessment::Assessed {
                    snapshot: snapshot.clone(),
                    checks: checks
                        .iter()
                        .map(|check| check.assessment().clone())
                        .collect(),
                },
                TableAssessment::Failed {
                    table,
                    error,
                    skipped_checks,
                } => TableAssessment::Failed {
                    table: table.clone(),
                    error: error.clone(),
                    skipped_checks: skipped_checks.clone(),
                },
            })
            .collect::<Vec<TableAssessment>>(),
    );
    let bare = AssessmentSummary::from_run(&bare);
    assert_eq!(bare.table_counts(), summary.table_counts());
    assert_eq!(bare.check_counts(), counts);
    assert_eq!(bare.prioritized_findings(), findings);
}

#[test]
fn empty_requests_and_tables_with_zero_selected_rules_supply_no_completed_coverage() {
    let config = config(SAMPLE);
    let runner = DiagnosticRunner::new(config.rules(), TIME);
    let empty = runner.run([]);
    let summary = AssessmentSummary::from_run(&empty);
    assert_eq!(summary.table_counts(), TableCounts::default());
    assert_eq!(summary.check_counts(), CheckCounts::default());
    assert!(summary.prioritized_findings().is_empty());

    let source = snapshot("loaded", &[5_000], 4_900);
    let policies = RulePolicies::default();
    let run = DiagnosticRunner::new(&policies, TIME).run([DiagnosticInput::Loaded(&source)]);
    let summary = AssessmentSummary::from_run(&run);
    assert_eq!(summary.table_counts().requested(), 1);
    assert_eq!(summary.table_counts().loaded_without_selected_checks, 1);
    assert_eq!(summary.table_counts().with_completed_checks, 0);
    assert_eq!(summary.check_counts(), CheckCounts::default());
    assert!(summary.prioritized_findings().is_empty());
}

#[test]
fn all_failed_tables_count_selected_skips_without_including_disabled_rules() {
    let mut sample: serde_json::Value = serde_json::from_str(SAMPLE).unwrap();
    let rules = sample["rules"].as_object_mut().unwrap();
    rules.remove("small_files");
    rules.remove("partitions");
    let config = config(&sample.to_string());
    let source = snapshot("unavailable", &[], 0);
    let runner = DiagnosticRunner::new(config.rules(), TIME);
    let run = runner.run([failure(&source), failure(&source)]);
    let summary = AssessmentSummary::from_run(&run);
    assert_eq!(
        summary.table_counts(),
        TableCounts {
            failed: 2,
            ..TableCounts::default()
        }
    );
    assert_eq!(summary.table_counts().requested(), 2);
    assert_eq!(
        summary.check_counts(),
        CheckCounts {
            skipped_source_failure: 2,
            ..CheckCounts::default()
        }
    );
    assert_eq!(summary.check_counts().selected(), 2);
    assert_eq!(summary.check_counts().on_loaded_tables(), 0);
    assert_eq!(summary.check_counts().completed(), 0);
    assert!(summary.prioritized_findings().is_empty());
    for table in &run.tables {
        assert!(
            matches!(table, TableAssessment::Failed { skipped_checks, .. } if skipped_checks.len() == 1 && skipped_checks[0].rule_id == "updates.recency")
        );
    }
}

#[test]
fn healthy_and_finding_only_runs_both_complete_without_conflating_checks_and_findings() {
    let config = config(SAMPLE);
    let runner = DiagnosticRunner::new(config.rules(), TIME);
    let balanced = snapshot("balanced", &[5_000, 5_000], 4_900);
    let flagged = snapshot("flagged", &[128, 1_048_576], 0);

    let run = runner.run([DiagnosticInput::Loaded(&balanced)]);
    let summary = AssessmentSummary::from_run(&run);
    assert_eq!(
        summary.check_counts(),
        CheckCounts {
            passed: 3,
            ..CheckCounts::default()
        }
    );
    assert_eq!(summary.check_counts().completed(), 3);
    assert_eq!(summary.table_counts().with_completed_checks, 1);
    assert!(summary.prioritized_findings().is_empty());

    let run = runner.run([DiagnosticInput::Loaded(&flagged)]);
    let summary = AssessmentSummary::from_run(&run);
    assert_eq!(
        summary.check_counts(),
        CheckCounts {
            with_findings: 3,
            ..CheckCounts::default()
        }
    );
    assert_eq!(summary.check_counts().completed(), 3);
    assert_eq!(summary.table_counts().with_completed_checks, 1);
    assert_eq!(summary.prioritized_findings().len(), 4);
}

fn finding(severity: Severity, observation: &str) -> Finding {
    Finding {
        severity,
        observation: observation.into(),
        thresholds: vec![],
        likely_impact: "Synthetic impact".into(),
        recommendation: "Inspect the synthetic fixture".into(),
        limitations: vec![],
    }
}

fn check(rule: &str, findings: Vec<Finding>, partial: bool) -> CheckAssessment {
    let context = CheckContext {
        rule_id: rule.into(),
        rule_version: "1".into(),
        policy: PolicyReference {
            id: "summary-test".into(),
            revision: "1".into(),
        },
    };
    let value = MetricValue::Count(7);
    let mut evidence = Evidence {
        metric: "observed_entries".into(),
        value: Metadata::Complete(value.clone()),
        provenance: "synthetic fixture".into(),
    };
    if partial {
        let reason = "Inventory subset only".to_owned();
        evidence.value = Metadata::Partial {
            value,
            reason: reason.clone(),
        };
        CheckAssessment::partial(context, vec![evidence], findings, reason).unwrap()
    } else {
        CheckAssessment::completed(context, vec![evidence], findings).unwrap()
    }
}

fn assessed(id: &str, adapter: &str, checks: Vec<CheckAssessment>) -> TableAssessment {
    let mut snap = snapshot(id, &[], 0).identity;
    snap.adapter.name = adapter.into();
    TableAssessment::Assessed {
        snapshot: snap,
        checks,
    }
}

#[test]
fn rankings_use_severity_table_adapter_and_rule_then_original_position() {
    use Severity::{Critical, Info, Warning};

    let run = ScanAssessment::new(
        TIME,
        vec![
            assessed(
                "zeta",
                "delta",
                vec![check(
                    "layout.a",
                    vec![finding(Warning, "zeta warning")],
                    false,
                )],
            ),
            assessed(
                "alpha",
                "delta",
                vec![
                    check(
                        "layout.z",
                        vec![finding(Warning, "alpha delta rule z")],
                        false,
                    ),
                    check(
                        "layout.a",
                        vec![
                            finding(Warning, "first emitted"),
                            finding(Warning, "second emitted"),
                        ],
                        false,
                    ),
                    check("layout.a", vec![finding(Warning, "later check")], false),
                ],
            ),
            assessed(
                "alpha",
                "another-adapter",
                vec![check(
                    "layout.z",
                    vec![
                        finding(Warning, "alpha other adapter"),
                        finding(Info, "lowest severity"),
                    ],
                    false,
                )],
            ),
            assessed(
                "zulu",
                "delta",
                vec![check(
                    "layout.q",
                    vec![finding(Critical, "partial critical")],
                    true,
                )],
            ),
            assessed(
                "alpha",
                "delta",
                vec![check(
                    "layout.a",
                    vec![finding(Warning, "later identical table")],
                    false,
                )],
            ),
        ],
    );
    let summary = AssessmentSummary::from_run(&run);
    let ranks = summary.prioritized_findings();
    assert_eq!(
        ranks
            .iter()
            .map(|entry| entry.finding.observation.as_str())
            .collect::<Vec<_>>(),
        [
            "partial critical",
            "alpha other adapter",
            "first emitted",
            "second emitted",
            "later check",
            "later identical table",
            "alpha delta rule z",
            "zeta warning",
            "lowest severity",
        ]
    );
    assert_eq!(
        ranks[0].position,
        FindingPosition {
            table_index: 3,
            check_index: 0,
            finding_index: 0
        }
    );
    assert!(
        matches!(ranks[0].assessment.outcome(), CheckOutcome::Partial { reason } if reason == "Inventory subset only")
    );
    assert!(matches!(
        ranks[0].assessment.evidence()[0].value,
        Metadata::Partial { .. }
    ));
    assert_eq!(summary.table_counts().with_completed_checks, 4);
    assert_eq!(summary.check_counts().partial, 1);
    assert_eq!(summary.check_counts().completed(), 6);
    for rank in ranks {
        let position = rank.position;
        let TableAssessment::Assessed { snapshot, checks } = &run.tables[position.table_index]
        else {
            panic!("a finding must refer to a loaded snapshot");
        };
        assert!(std::ptr::eq(rank.snapshot, snapshot));
        assert!(std::ptr::eq(rank.assessment, &checks[position.check_index]));
        assert!(std::ptr::eq(
            rank.finding,
            &rank.assessment.findings()[position.finding_index]
        ));
    }
}
