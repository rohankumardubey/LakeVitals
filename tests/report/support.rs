use std::path::Path;

use lakevitals::{
    config::ScanConfig,
    diagnostics::{DiagnosticInput, DiagnosticRun, DiagnosticRunner},
    model::{ScanError, ScanErrorKind, UnixMillis},
    report::{JsonReport, ReportTarget},
    summary::AssessmentSummary,
};

use super::{diagnostic_snapshots::snapshot, metadata};

pub const PRIVATE: &str = "private-report-fixture-token";

pub fn config() -> ScanConfig {
    ScanConfig::from_json(
        include_str!("../../lakevitals.example.json"),
        Path::new(env!("CARGO_MANIFEST_DIR")),
    )
    .unwrap()
}

pub fn mixed_run() -> DiagnosticRun {
    use lakevitals::model::{Metadata, UnavailableReason};

    let findings = snapshot("finding-table", &[128, 1_048_576], 4_900);
    let mut incomplete = snapshot("incomplete-table", &[128, 1_048_576], 5_001);
    incomplete.metadata.partition_columns = Metadata::Complete(vec![]);
    if let Metadata::Complete(files) = &mut incomplete.metadata.active_files {
        files[1].size_bytes = metadata::unavailable(UnavailableReason::Missing);
    }
    let failed = snapshot("failed-table", &[], 0);
    DiagnosticRunner::new(config().rules(), UnixMillis(5_000)).run([
        DiagnosticInput::Loaded(&findings),
        DiagnosticInput::Loaded(&incomplete),
        DiagnosticInput::SourceFailed {
            table: failed.identity.table,
            error: ScanError {
                kind: ScanErrorKind::AccessDenied,
                message: PRIVATE.into(),
            },
        },
    ])
}

pub fn mixed_report() -> JsonReport {
    let run = mixed_run();
    JsonReport::from_summary(
        &AssessmentSummary::from_run(&run),
        &[
            ReportTarget::new("source-a"),
            ReportTarget::new("source-a"),
            ReportTarget::new("source-b"),
        ],
    )
    .unwrap()
}
