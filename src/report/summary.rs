use serde::{Deserialize, Serialize};

use crate::summary::{AssessmentSummary, FindingPosition};

use super::Integer;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReportSummary {
    pub tables: TableCoverage,
    pub checks: CheckCoverage,
    /// Ordered references into the report's table, check, and finding arrays.
    pub prioritized_findings: Vec<FindingReference>,
}

impl From<&AssessmentSummary<'_>> for ReportSummary {
    fn from(summary: &AssessmentSummary<'_>) -> Self {
        let tables = summary.table_counts();
        let checks = summary.check_counts();
        Self {
            tables: TableCoverage {
                requested: count(tables.requested()),
                loaded: count(tables.loaded),
                failed: count(tables.failed),
                loaded_without_selected_checks: count(tables.loaded_without_selected_checks),
                with_completed_checks: count(tables.with_completed_checks),
            },
            checks: CheckCoverage {
                selected: count(checks.selected()),
                on_loaded_tables: count(checks.on_loaded_tables()),
                completed: count(checks.completed()),
                passed: count(checks.passed),
                with_findings: count(checks.with_findings),
                partial: count(checks.partial),
                not_assessed: count(checks.not_assessed),
                errors: count(checks.errors),
                skipped_source_failure: count(checks.skipped_source_failure),
            },
            prioritized_findings: summary
                .prioritized_findings()
                .iter()
                .map(|rank| rank.position.into())
                .collect(),
        }
    }
}

fn count(value: usize) -> Integer<u64> {
    Integer(value as u64)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableCoverage {
    pub requested: Integer<u64>,
    pub loaded: Integer<u64>,
    pub failed: Integer<u64>,
    pub loaded_without_selected_checks: Integer<u64>,
    pub with_completed_checks: Integer<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CheckCoverage {
    pub selected: Integer<u64>,
    pub on_loaded_tables: Integer<u64>,
    pub completed: Integer<u64>,
    pub passed: Integer<u64>,
    pub with_findings: Integer<u64>,
    pub partial: Integer<u64>,
    pub not_assessed: Integer<u64>,
    pub errors: Integer<u64>,
    pub skipped_source_failure: Integer<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FindingReference {
    pub table_index: usize,
    pub check_index: usize,
    pub finding_index: usize,
}

impl From<FindingPosition> for FindingReference {
    fn from(value: FindingPosition) -> Self {
        Self {
            table_index: value.table_index,
            check_index: value.check_index,
            finding_index: value.finding_index,
        }
    }
}
