//! Execute built-in diagnostics over normalized snapshots supplied by callers.

mod errors;
mod policies;
mod run;

use crate::{
    checks::{file_sizes::FileSizeProfile, partitions::PartitionProfile},
    model::{CheckAssessment, Metadata, ScanAssessment, TableAssessment},
};

pub use policies::RulePolicies;
pub use run::{DiagnosticInput, DiagnosticRunner};

pub type DiagnosticRun = ScanAssessment<DiagnosticResult>;
pub type TableDiagnostics = TableAssessment<DiagnosticResult>;

/// Rule-specific measurements retain their original completeness and units.
/// A report can inspect them without rerunning the rule or downcasting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagnosticDetails {
    SmallFiles(Metadata<FileSizeProfile>),
    Recency { age_millis: Metadata<u64> },
    Partitions(Metadata<PartitionProfile>),
}

/// One selected rule's outcome. A failed evaluation has no diagnostic details.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticResult {
    assessment: CheckAssessment,
    details: Option<DiagnosticDetails>,
}

impl DiagnosticResult {
    pub fn assessment(&self) -> &CheckAssessment {
        &self.assessment
    }

    pub fn details(&self) -> Option<&DiagnosticDetails> {
        self.details.as_ref()
    }
}

impl AsRef<CheckAssessment> for DiagnosticResult {
    fn as_ref(&self) -> &CheckAssessment {
        self.assessment()
    }
}
