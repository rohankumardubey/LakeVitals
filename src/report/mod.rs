//! Versioned report data and a pure JSON reader and writer.

mod check;
mod details;
mod error;
mod html;
mod identity;
mod schema;
mod summary;
mod value;

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    diagnostics::TableDiagnostics,
    model::{ScanErrorKind, TableAssessment},
    summary::AssessmentSummary,
};

pub use check::*;
pub use details::*;
pub use error::ReportError;
pub use identity::{ReportFormat, ReportIdentity, ReportRevision, ReportTarget};
pub use schema::{ReportField, ReportType, Timezone};
pub use summary::{CheckCoverage, FindingReference, ReportSummary, TableCoverage};
pub use value::{Integer, ReportMetadata, ReportReason, ReportUnavailable, UnavailableCode};

pub const REPORT_SCHEMA_VERSION: u32 = 1;

/// Version 1 of the public JSON report. Build it from a summary once and
/// reuse the same data in each report consumer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct JsonReport(ReportDocument);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReportDocument {
    schema_version: u32,
    model_version: u32,
    tool_version: String,
    assessed_at_utc_ms: Integer<i64>,
    summary: ReportSummary,
    tables: Vec<ReportTable>,
}

impl JsonReport {
    /// Map an assessment summary and one source identity per requested table.
    /// Projection honors the run's request order and summary's finding order.
    pub fn from_summary(
        summary: &AssessmentSummary<'_>,
        targets: &[ReportTarget<'_>],
    ) -> Result<Self, ReportError> {
        let run = summary.run();
        if targets.len() != run.tables.len() {
            return Err(ReportError::TargetCountMismatch);
        }
        let tables = run
            .tables
            .iter()
            .zip(targets)
            .enumerate()
            .map(|(index, (table, target))| ReportTable::project(table, target, index))
            .collect::<Result<_, _>>()?;
        Ok(Self(ReportDocument {
            schema_version: REPORT_SCHEMA_VERSION,
            model_version: run.model_version(),
            tool_version: run.tool_version().to_owned(),
            assessed_at_utc_ms: Integer(run.assessed_at.0),
            summary: summary.into(),
            tables,
        }))
    }

    /// Read a report with a compatible schema version. Locations in errors
    /// refer to the report text, and raw parser messages are omitted.
    pub fn from_json(json: &str) -> Result<Self, ReportError> {
        let value: Value = serde_json::from_str(json)?;
        let version = value
            .get("schema_version")
            .and_then(Value::as_u64)
            .ok_or(ReportError::MissingSchemaVersion)?;
        if version != u64::from(REPORT_SCHEMA_VERSION) {
            return Err(ReportError::UnsupportedSchemaVersion(version));
        }
        // Deserialize from the original text so repeated fields remain visible.
        let document: ReportDocument = serde_json::from_str(json)?;
        // Derived visitors can accept positional arrays and implicit nulls.
        // Require the documented wire field shapes while allowing key order
        // and whitespace to differ.
        if serde_json::to_value(&document).map_err(|_| ReportError::Encode)? != value {
            return Err(ReportError::InvalidShape);
        }
        let report = Self(document);
        if report.tables().iter().any(|table| matches!(
            table, ReportTable::Loaded { checks, .. } if checks.iter().any(|check| !check.consistent())
        )) {
            return Err(ReportError::InvalidOutcome);
        }
        report.validate_references()?;
        Ok(report)
    }

    /// Pretty JSON in fixed field order, with a trailing line feed.
    pub fn to_json(&self) -> Result<String, ReportError> {
        let mut json = serde_json::to_string_pretty(self).map_err(|_| ReportError::Encode)?;
        json.push('\n');
        Ok(json)
    }

    /// Render this report as a standalone HTML document with embedded styles.
    pub fn to_html(&self) -> String {
        html::render(self)
    }

    pub fn schema_version(&self) -> u32 {
        self.0.schema_version
    }
    pub fn model_version(&self) -> u32 {
        self.0.model_version
    }
    pub fn tool_version(&self) -> &str {
        &self.0.tool_version
    }
    pub fn assessed_at_utc_ms(&self) -> i64 {
        self.0.assessed_at_utc_ms.0
    }
    pub fn summary(&self) -> &ReportSummary {
        &self.0.summary
    }
    pub fn tables(&self) -> &[ReportTable] {
        &self.0.tables
    }

    pub fn finding(&self, reference: FindingReference) -> Option<&ReportFinding> {
        let ReportTable::Loaded { checks, .. } = self.tables().get(reference.table_index)? else {
            return None;
        };
        checks
            .get(reference.check_index)?
            .findings
            .get(reference.finding_index)
    }

    fn validate_references(&self) -> Result<(), ReportError> {
        let finding_count: usize = self
            .tables()
            .iter()
            .map(|table| match table {
                ReportTable::Loaded { checks, .. } => {
                    checks.iter().map(|check| check.findings.len()).sum()
                }
                ReportTable::SourceFailed { .. } => 0,
            })
            .sum();
        let references = &self.summary().prioritized_findings;
        let mut seen = HashSet::new();
        if references.len() != finding_count
            || references
                .iter()
                .any(|&item| self.finding(item).is_none() || !seen.insert(item))
        {
            return Err(ReportError::InvalidFindingReferences);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
pub enum ReportTable {
    Loaded {
        identity: ReportIdentity,
        snapshot: ReportRevision,
        checks: Vec<ReportCheck>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        schema: Option<ReportMetadata<Vec<ReportField>>>,
    },
    SourceFailed {
        identity: ReportIdentity,
        error: SourceErrorCode,
        skipped_checks: Vec<ReportContext>,
    },
}

impl ReportTable {
    fn project(
        table: &TableDiagnostics,
        target: &ReportTarget<'_>,
        index: usize,
    ) -> Result<Self, ReportError> {
        if !identity::is_public_label(target.source_id) {
            return Err(ReportError::InvalidSourceId { table_index: index });
        }
        let mismatch = ReportError::SchemaSnapshotMismatch { table_index: index };
        match table {
            TableAssessment::Assessed { snapshot, checks } => {
                let schema = if let Some(source) = target.snapshot {
                    if &source.identity != snapshot {
                        return Err(mismatch);
                    }
                    Some(ReportMetadata::project(&source.metadata.schema, |fields| {
                        fields.iter().map(Into::into).collect()
                    }))
                } else {
                    None
                };
                Ok(Self::Loaded {
                    identity: ReportIdentity::project(target.source_id, &snapshot.table),
                    snapshot: snapshot.into(),
                    checks: checks.iter().map(Into::into).collect(),
                    schema,
                })
            }
            TableAssessment::Failed {
                table,
                error,
                skipped_checks,
            } => {
                if target.snapshot.is_some() {
                    return Err(mismatch);
                }
                Ok(Self::SourceFailed {
                    identity: ReportIdentity::project(target.source_id, table),
                    error: error.kind.into(),
                    skipped_checks: skipped_checks.iter().map(Into::into).collect(),
                })
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceErrorCode {
    AccessDenied,
    NotFound,
    InvalidTable,
    UnsupportedFeature,
    Io,
}

impl From<ScanErrorKind> for SourceErrorCode {
    fn from(kind: ScanErrorKind) -> Self {
        match kind {
            ScanErrorKind::AccessDenied => Self::AccessDenied,
            ScanErrorKind::NotFound => Self::NotFound,
            ScanErrorKind::InvalidTable => Self::InvalidTable,
            ScanErrorKind::UnsupportedFeature => Self::UnsupportedFeature,
            ScanErrorKind::Io => Self::Io,
        }
    }
}
