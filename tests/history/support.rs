use std::path::Path;

use lakevitals::{
    config::ScanConfig,
    diagnostics::{DiagnosticInput, DiagnosticRunner, RulePolicies},
    model::{NormalizedSnapshot, UnixMillis},
    report::{JsonReport, ReportTarget},
    summary::AssessmentSummary,
};

pub fn config() -> ScanConfig {
    ScanConfig::from_json(
        include_str!("../../lakevitals.example.json"),
        Path::new(env!("CARGO_MANIFEST_DIR")),
    )
    .unwrap()
}

pub fn small_files() -> RulePolicies {
    RulePolicies::new(config().rules().small_files().cloned(), None, None)
}

pub fn report(
    policies: &RulePolicies,
    snapshots: &[NormalizedSnapshot],
    assessed_at: i64,
    source: &str,
) -> JsonReport {
    let run = DiagnosticRunner::new(policies, UnixMillis(assessed_at))
        .run(snapshots.iter().map(DiagnosticInput::Loaded));
    let targets: Vec<_> = snapshots
        .iter()
        .map(|snapshot| ReportTarget::new(source).with_schema_from(snapshot))
        .collect();
    JsonReport::from_summary(&AssessmentSummary::from_run(&run), &targets).unwrap()
}
