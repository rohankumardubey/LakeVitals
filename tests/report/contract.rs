use std::num::NonZeroU64;

use lakevitals::{
    checks::recency::RecencyPolicy,
    diagnostics::{DiagnosticInput, DiagnosticRunner, RulePolicies},
    model::{
        DataType, Metadata, ScanError, ScanErrorKind, SchemaField, Severity, TableAssessment,
        UnavailableMetadata, UnavailableReason, UnixMillis,
    },
    report::{
        Integer, JsonReport, Provenance, ReportError, ReportMetadata, ReportReason, ReportTable,
        ReportTarget, ReportType, Timezone,
    },
    summary::AssessmentSummary,
};
use serde_json::{Value, json};

use super::{
    diagnostic_snapshots::snapshot,
    metadata,
    support::{PRIVATE, config, mixed_report, mixed_run},
};

#[test]
fn mixed_report_matches_shared_coverage_order_and_original_outcomes() {
    let run = mixed_run();
    let assessment = AssessmentSummary::from_run(&run);
    let report = mixed_report();
    let summary = report.summary();
    assert_eq!(
        summary.tables.requested.0,
        assessment.table_counts().requested() as u64
    );
    assert_eq!(
        summary.checks.selected.0,
        assessment.check_counts().selected() as u64
    );
    assert_eq!(
        summary.checks.completed.0,
        assessment.check_counts().completed() as u64
    );
    assert_eq!(
        [
            summary.checks.passed.0,
            summary.checks.with_findings.0,
            summary.checks.partial.0,
            summary.checks.not_assessed.0,
            summary.checks.errors.0,
            summary.checks.skipped_source_failure.0
        ],
        [1, 2, 1, 1, 1, 3],
    );
    assert_eq!(summary.prioritized_findings.len(), 3);
    for (reference, rank) in summary
        .prioritized_findings
        .iter()
        .zip(assessment.prioritized_findings())
    {
        assert_eq!(*reference, rank.position.into());
        assert_eq!(
            report.finding(*reference).unwrap().observation,
            rank.finding.observation
        );
    }

    let encoded = report.to_json().unwrap();
    let wire: Value = serde_json::from_str(&encoded).unwrap();
    assert_eq!(wire["schema_version"], 1);
    assert_eq!(wire["model_version"], run.model_version());
    assert_eq!(wire["assessed_at_utc_ms"], "5000");
    let outcome = |table: usize, rule: usize| &wire["tables"][table]["checks"][rule]["outcome"];
    assert_eq!(outcome(0, 0), &json!({"status":"findings"}));
    assert_eq!(outcome(0, 1), &json!({"status":"passed"}));
    assert_eq!(
        outcome(1, 0),
        &json!({"status":"partial","reason":"incomplete_file_sizes"})
    );
    assert_eq!(
        outcome(1, 1),
        &json!({"status":"error","error":{"code":"future_commit","ahead_ms":"1"}})
    );
    assert_eq!(
        outcome(1, 2),
        &json!({"status":"not_assessed","reason":{"code":"not_collected","detail":"unpartitioned"}})
    );
    assert_eq!(wire["tables"][2]["status"], "source_failed");
    assert_eq!(wire["tables"][2]["error"], "access_denied");
    assert_eq!(
        wire["tables"][2]["skipped_checks"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert!(wire["tables"][2].get("snapshot").is_none());
    assert!(!encoded.contains(PRIVATE));
    assert_eq!(JsonReport::from_json(&encoded).unwrap(), report);
    assert_eq!(mixed_report().to_json().unwrap(), encoded);
}

#[test]
fn opt_in_nested_schema_and_exact_integers_round_trip() {
    let mut source = snapshot("schema-table", &[u64::MAX - 1, 1], i64::MIN);
    source.identity.collected_at = UnixMillis(-7);
    if let Metadata::Complete(commit) = &mut source.metadata.last_commit {
        commit.provenance = "_delta_log/00000000000000000007.json:commitInfo.timestamp".into();
    }
    source.metadata.schema = Metadata::Complete(vec![SchemaField {
        name: "items".into(),
        nullable: false,
        data_type: DataType::List {
            element_nullable: true,
            element: Box::new(DataType::Struct(vec![
                SchemaField {
                    name: "quantities".into(),
                    nullable: true,
                    data_type: DataType::Map {
                        key: Box::new(DataType::Utf8),
                        value: Box::new(DataType::Decimal {
                            precision: 15,
                            scale: -2,
                        }),
                        value_nullable: false,
                    },
                },
                SchemaField {
                    name: "stamp".into(),
                    nullable: false,
                    data_type: DataType::Timestamp {
                        timezone: Some("UTC".into()),
                    },
                },
                SchemaField {
                    name: "local_stamp".into(),
                    nullable: true,
                    data_type: DataType::Timestamp { timezone: None },
                },
            ])),
        },
    }]);
    let run = DiagnosticRunner::new(config().rules(), UnixMillis(i64::MAX))
        .run([DiagnosticInput::Loaded(&source)]);
    let report = JsonReport::from_summary(
        &AssessmentSummary::from_run(&run),
        &[ReportTarget::new("region-a").with_schema_from(&source)],
    )
    .unwrap();
    let encoded = report.to_json().unwrap();
    let read = JsonReport::from_json(&encoded).unwrap();
    assert_eq!(read, report);
    assert_eq!(read.assessed_at_utc_ms(), i64::MAX);
    let [
        ReportTable::Loaded {
            snapshot,
            schema: Some(ReportMetadata::Complete { value }),
            ..
        },
    ] = read.tables()
    else {
        panic!("explicit schema projection expected")
    };
    assert_eq!(snapshot.collected_at_utc_ms, Integer(-7));
    let ReportType::List {
        element,
        element_nullable: true,
    } = &value[0].data_type
    else {
        panic!("nullable list elements expected")
    };
    let ReportType::Struct { fields } = element.as_ref() else {
        panic!("nested struct expected")
    };
    assert!(fields[0].nullable);
    assert!(
        matches!(&fields[0].data_type, ReportType::Map { value, value_nullable: false, .. }
        if **value == ReportType::Decimal { precision: 15, scale: -2 })
    );
    assert!(
        matches!(&fields[1].data_type, ReportType::Timestamp { timezone: Timezone::Named { name } } if name == "UTC")
    );
    assert_eq!(
        fields[2].data_type,
        ReportType::Timestamp {
            timezone: Timezone::Naive
        }
    );

    let wire: Value = serde_json::from_str(&encoded).unwrap();
    let checks = &wire["tables"][0]["checks"];
    assert!(!encoded.contains("_delta_log/"));
    assert_eq!(
        checks[1]["evidence"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["metric"] == "commit_timestamp")
            .unwrap()["provenance"],
        "delta_commit_timestamp",
    );
    let metric = |rule: usize, name: &str| {
        checks[rule]["evidence"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["metric"] == name)
            .unwrap()["value"]["value"]
            .clone()
    };
    assert_eq!(
        metric(0, "measured_bytes"),
        json!({"unit":"bytes","value":"18446744073709551615"})
    );
    assert_eq!(
        metric(0, "small_file_byte_share"),
        json!({"unit":"ratio","numerator":"1","denominator":"18446744073709551615"})
    );
    assert_eq!(
        metric(1, "commit_timestamp"),
        json!({"unit":"timestamp_utc_ms","value":"-9223372036854775808"})
    );
    assert_eq!(
        metric(1, "commit_age_millis"),
        json!({"unit":"duration_ms","value":"18446744073709551615"})
    );
}

#[test]
fn export_omits_raw_metadata_text_and_locations_but_keeps_typed_coverage() {
    let mut source = snapshot("redaction-table", &[0, 0], 5_000);
    source.identity.table.location = Some(format!("s3://private/{PRIVATE}"));
    source.identity.adapter.version = format!("token={PRIVATE}");
    if let Metadata::Complete(commit) = &mut source.metadata.last_commit {
        commit.provenance = format!("private path {PRIVATE}");
    }
    if let Metadata::Complete(files) = &mut source.metadata.active_files {
        files[0].path = format!("dir/{PRIVATE}");
        files[0].partition_values =
            Metadata::Complete([("region".into(), Some(PRIVATE.into()))].into());
    }
    source.metadata.schema = Metadata::Partial {
        reason: format!("private reason {PRIVATE}"),
        value: vec![SchemaField {
            name: format!("s3://private/{PRIVATE}"),
            nullable: false,
            data_type: DataType::Unsupported(PRIVATE.into()),
        }],
    };
    let run = DiagnosticRunner::new(config().rules(), UnixMillis(5_000))
        .run([DiagnosticInput::Loaded(&source)]);
    let summary = AssessmentSummary::from_run(&run);
    let report = JsonReport::from_summary(
        &summary,
        &[ReportTarget::new("source-a").with_schema_from(&source)],
    )
    .unwrap();
    let text = report.to_json().unwrap();
    assert!(!text.contains(PRIVATE));
    let [
        ReportTable::Loaded {
            snapshot,
            schema: Some(ReportMetadata::Partial { value, reason }),
            checks,
            ..
        },
    ] = report.tables()
    else {
        panic!("partial schema and loaded table expected")
    };
    assert_eq!(snapshot.adapter_version, None);
    assert_eq!(*reason, ReportReason::Redacted);
    assert_eq!(value[0].name, None);
    assert_eq!(value[0].data_type, ReportType::Unsupported);
    assert_eq!(
        checks[1]
            .evidence
            .iter()
            .find(|value| value.metric == "commit_timestamp")
            .unwrap()
            .provenance,
        Provenance::Redacted
    );
    let wire: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        wire["tables"][0]["checks"][0]["details"]["profile"]["value"]["measured_bytes"],
        "0"
    );

    let default = JsonReport::from_summary(&summary, &[ReportTarget::new("source-a")]).unwrap();
    let wire: Value = serde_json::from_str(&default.to_json().unwrap()).unwrap();
    assert!(wire["tables"][0].get("schema").is_none());
    let mut stale = source.clone();
    stale.identity.revision = "older".into();
    assert_eq!(
        JsonReport::from_summary(
            &summary,
            &[ReportTarget::new("source-a").with_schema_from(&stale)]
        ),
        Err(ReportError::SchemaSnapshotMismatch { table_index: 0 }),
    );
    let failure =
        JsonReport::from_summary(&summary, &[ReportTarget::new(&format!("s3://{PRIVATE}"))])
            .unwrap_err();
    assert_eq!(failure, ReportError::InvalidSourceId { table_index: 0 });
    assert!(!failure.to_string().contains(PRIVATE));
}

#[test]
fn selected_aliases_and_typed_source_errors_replace_unclassified_fields() {
    let mut run = mixed_run();
    let [
        TableAssessment::Assessed { snapshot, .. },
        _,
        TableAssessment::Failed {
            table,
            error,
            skipped_checks,
        },
    ] = run.tables.as_mut_slice()
    else {
        panic!("expected a mixed assessment");
    };
    snapshot.table.id = PRIVATE.into();
    table.id = PRIVATE.into();
    error.message = format!("https://example.invalid/?token={PRIVATE}\x1b[31m");
    skipped_checks[0].policy.id = format!("token={PRIVATE}");
    skipped_checks[1]
        .policy
        .revision
        .push_str(&format!(";token={PRIVATE}"));
    let report = JsonReport::from_summary(
        &AssessmentSummary::from_run(&run),
        &[
            ReportTarget::new("source-a").with_table_alias("public-orders"),
            ReportTarget::new("source-a"),
            ReportTarget::new("source-b").with_table_alias(&format!("token={PRIVATE}")),
        ],
    )
    .unwrap();
    let json = report.to_json().unwrap();
    let html = report.to_html();
    for output in [&json, &html] {
        assert!(output.contains("public-orders"));
        assert!(
            !output.contains(PRIVATE),
            "invalid aliases must not fall back"
        );
    }
    let wire: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(wire["tables"][2]["identity"]["table_id"], Value::Null);
    assert_eq!(wire["tables"][2]["error"], "access_denied");
    assert_eq!(
        wire["tables"][2]["skipped_checks"][0]["policy_id"],
        Value::Null
    );
    assert_eq!(
        wire["tables"][2]["skipped_checks"][1]["policy_revision"],
        Value::Null
    );
    assert_eq!(report.summary(), mixed_report().summary());
    assert!(html.contains("Source metadata access was denied."));
}

#[test]
fn unavailable_reason_codes_survive_json_round_trip() {
    for (reason, code) in [
        (UnavailableReason::NotCollected, "not_collected"),
        (UnavailableReason::Missing, "missing"),
        (UnavailableReason::Unsupported, "unsupported"),
        (UnavailableReason::Inaccessible, "inaccessible"),
    ] {
        let mut source = snapshot("missing-metadata", &[128], 0);
        source.metadata.last_commit = metadata::unavailable(reason);
        source.metadata.schema = metadata::unavailable(reason);
        let run = DiagnosticRunner::new(config().rules(), UnixMillis(5_000))
            .run([DiagnosticInput::Loaded(&source)]);
        let report = JsonReport::from_summary(
            &AssessmentSummary::from_run(&run),
            &[ReportTarget::new("source").with_schema_from(&source)],
        )
        .unwrap();
        let encoded = report.to_json().unwrap();
        assert_eq!(JsonReport::from_json(&encoded).unwrap(), report);
        let wire: Value = serde_json::from_str(&encoded).unwrap();
        let table = &wire["tables"][0];
        assert_eq!(
            table["schema"],
            json!({"status":"unavailable","reason":{"code":code,"detail":"redacted"}})
        );
        assert_eq!(
            table["checks"][1]["outcome"],
            json!({"status":"not_assessed","reason":{"code":code,"detail":"redacted"}})
        );
        assert!(
            table["checks"][1]["details"]["age_ms"]
                .get("value")
                .is_none()
        );
    }
}

#[test]
fn synthetic_golden_fixture_matches_an_independently_specified_export() {
    let mut table = snapshot("golden-table", &[], 0);
    table.metadata.last_commit = Metadata::Unavailable(UnavailableMetadata {
        reason: UnavailableReason::Missing,
        detail: "No synthetic timestamp".into(),
    });
    let failed = snapshot("golden-failed", &[], 0);
    let policy = RecencyPolicy::new(
        "golden-recency",
        NonZeroU64::new(1_000),
        200,
        Severity::Warning,
    )
    .unwrap();
    let policies = RulePolicies::new(None, Some(policy), None);
    let run = DiagnosticRunner::new(&policies, UnixMillis(8_000)).run([
        DiagnosticInput::Loaded(&table),
        DiagnosticInput::SourceFailed {
            table: failed.identity.table,
            error: ScanError {
                kind: ScanErrorKind::NotFound,
                message: "Synthetic source unavailable".into(),
            },
        },
    ]);
    let report = JsonReport::from_summary(
        &AssessmentSummary::from_run(&run),
        &[
            ReportTarget::new("golden-source"),
            ReportTarget::new("golden-source"),
        ],
    )
    .unwrap();
    let golden = include_str!("../fixtures/reports/v1.json");
    let mut expected: Value = serde_json::from_str(golden).unwrap();
    expected["tool_version"] = json!(env!("CARGO_PKG_VERSION"));
    expected["model_version"] = json!(run.model_version());
    assert_eq!(
        serde_json::from_str::<Value>(&report.to_json().unwrap()).unwrap(),
        expected
    );
    assert_eq!(
        JsonReport::from_json(&expected.to_string()).unwrap(),
        report
    );
    JsonReport::from_json(golden).unwrap();
}
