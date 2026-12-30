//! Shared coverage and finding order for consumers of an assessment.

mod counts;
mod findings;

use crate::{
    diagnostics::DiagnosticResult,
    model::{CheckAssessment, ScanAssessment, TableAssessment},
};

pub use counts::{CheckCounts, TableCounts};
pub use findings::{FindingPosition, PrioritizedFinding};

/// A report-ready view of an assessment. Counts and ranking are derived once.
/// The original run remains available for profiles, evidence and reasons.
#[derive(Debug)]
pub struct AssessmentSummary<'run, C = DiagnosticResult> {
    run: &'run ScanAssessment<C>,
    tables: TableCounts,
    checks: CheckCounts,
    findings: Vec<PrioritizedFinding<'run>>,
}

impl<'run, C: AsRef<CheckAssessment>> AssessmentSummary<'run, C> {
    /// Summarize the diagnostic runner output or a scan of bare check
    /// assessments. Uses only recorded outcomes and findings.
    pub fn from_run(run: &'run ScanAssessment<C>) -> Self {
        let mut tables = TableCounts::default();
        let mut checks = CheckCounts::default();
        let mut findings = Vec::new();

        for (table_index, table) in run.tables.iter().enumerate() {
            match table {
                TableAssessment::Assessed {
                    snapshot,
                    checks: table_checks,
                } => {
                    tables.loaded += 1;
                    if table_checks.is_empty() {
                        tables.loaded_without_selected_checks += 1;
                    }
                    let mut has_completed_check = false;
                    for (check_index, result) in table_checks.iter().enumerate() {
                        let assessment = result.as_ref();
                        has_completed_check |= checks.record(assessment.outcome());
                        for (finding_index, finding) in assessment.findings().iter().enumerate() {
                            findings.push(PrioritizedFinding {
                                position: FindingPosition {
                                    table_index,
                                    check_index,
                                    finding_index,
                                },
                                snapshot,
                                assessment,
                                finding,
                            });
                        }
                    }
                    tables.with_completed_checks += usize::from(has_completed_check);
                }
                TableAssessment::Failed { skipped_checks, .. } => {
                    tables.failed += 1;
                    checks.skipped_source_failure += skipped_checks.len();
                }
            }
        }
        findings::prioritize(&mut findings);

        Self {
            run,
            tables,
            checks,
            findings,
        }
    }

    /// The original outcomes in request order, including failed tables and
    /// selected checks skipped because those sources failed to load.
    pub fn run(&self) -> &'run ScanAssessment<C> {
        self.run
    }

    pub fn table_counts(&self) -> TableCounts {
        self.tables
    }

    pub fn check_counts(&self) -> CheckCounts {
        self.checks
    }

    /// Findings ordered by severity, then table ID, adapter name and rule ID.
    /// Identical keys retain their original order in the run.
    /// Findings from partial assessments keep their original check outcome.
    pub fn prioritized_findings(&self) -> &[PrioritizedFinding<'run>] {
        &self.findings
    }
}
