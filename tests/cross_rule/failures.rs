use lakevitals::{
    diagnostics::{DiagnosticDetails, DiagnosticInput, DiagnosticRunner},
    model::{
        CheckOutcome, DiagnosticError, Metadata, MetricValue, TableAssessment, UnavailableMetadata,
        UnavailableReason,
    },
};

use super::diagnostic_snapshots::snapshot;
use super::support::{ASSESSED_AT, Basis, evidence, policies};

#[test]
fn repeated_table_identity_keeps_revisions_and_rule_failures_independent() {
    let policies = policies(Basis::Files);
    let mut at_limit = snapshot("revisited-table", &[u64::MAX, 0], i64::MIN);
    at_limit.identity.revision = "7".into();

    let mut overflow = snapshot("revisited-table", &[u64::MAX, 1], 3_799);
    overflow.identity.revision = "8".into();

    let mut duplicate = snapshot("revisited-table", &[100, 100], 3_900);
    duplicate.identity.revision = "9".into();
    if let Metadata::Complete(files) = &mut duplicate.metadata.active_files {
        files[1].path = files[0].path.clone();
    }
    let unavailable = UnavailableMetadata {
        reason: UnavailableReason::Unsupported,
        detail: "No revision timestamp from the synthetic adapter".into(),
    };
    duplicate.metadata.last_commit = Metadata::Unavailable(unavailable.clone());

    // Same table ID, distinct snapshots. An invalid file identity is scoped to
    // its own active inventory, even when other requests reuse its file paths.
    let run = DiagnosticRunner::new(&policies, ASSESSED_AT).run([
        DiagnosticInput::Loaded(&at_limit),
        DiagnosticInput::Loaded(&overflow),
        DiagnosticInput::Loaded(&duplicate),
    ]);
    let [
        TableAssessment::Assessed {
            snapshot: first,
            checks: limit_checks,
        },
        TableAssessment::Assessed {
            snapshot: second,
            checks: overflow_checks,
        },
        TableAssessment::Assessed {
            snapshot: third,
            checks: duplicate_checks,
        },
    ] = run.tables.as_slice()
    else {
        panic!("one result expected for each supplied revision");
    };
    assert_eq!(
        [first, second, third],
        [&at_limit.identity, &overflow.identity, &duplicate.identity]
    );

    assert_eq!(
        evidence(&limit_checks[0], "measured_bytes").value,
        Metadata::Complete(MetricValue::Bytes(u64::MAX))
    );
    assert_eq!(
        evidence(&limit_checks[2], "measured_bytes").value,
        Metadata::Complete(MetricValue::Bytes(u64::MAX))
    );
    assert_eq!(
        limit_checks[1].details(),
        Some(&DiagnosticDetails::Recency {
            age_millis: Metadata::Complete(9_223_372_036_854_780_808),
        })
    );
    assert_eq!(
        limit_checks[1].assessment().outcome(),
        &CheckOutcome::Findings
    );
    assert_eq!(
        overflow_checks[1].assessment().outcome(),
        &CheckOutcome::Findings
    );
    assert_eq!(
        evidence(&overflow_checks[1], "commit_age_millis").value,
        Metadata::Complete(MetricValue::DurationMillis(1_201))
    );
    assert_eq!(
        duplicate_checks[1].assessment().outcome(),
        &CheckOutcome::NotAssessed(unavailable)
    );

    for (checks, error) in [
        (overflow_checks, DiagnosticError::ByteCountOverflow),
        (duplicate_checks, DiagnosticError::DuplicateActivePath),
    ] {
        for (index, context) in [
            (0, policies.small_files().unwrap().context()),
            (2, policies.partitions().unwrap().context()),
        ] {
            let failed = &checks[index];
            assert_eq!(failed.assessment().outcome(), &CheckOutcome::Error(error));
            assert_eq!(failed.assessment().context(), &context);
            assert!(failed.assessment().findings().is_empty());
            assert!(failed.assessment().evidence().is_empty());
            assert!(failed.details().is_none());
        }
    }
}
