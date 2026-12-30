use std::error::Error;
use std::fmt;
use std::num::NonZeroU64;

use super::{
    Coverage, DiagnosticError, MODEL_VERSION, Metadata, SnapshotIdentity, TableIdentity,
    UnavailableMetadata, UnixMillis,
};

/// Numeric units are encoded in the variant rather than inferred from a label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetricValue {
    Count(u64),
    Bytes(u64),
    /// Exact fraction, without floating-point rounding or a zero denominator.
    Ratio {
        numerator: u64,
        denominator: NonZeroU64,
    },
    Timestamp(UnixMillis),
    DurationMillis(u64),
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evidence {
    pub metric: String,
    pub value: Metadata<MetricValue>,
    pub provenance: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Comparison {
    LessThan,
    LessThanOrEqual,
    Equal,
    GreaterThanOrEqual,
    GreaterThan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Threshold {
    pub metric: String,
    pub comparison: Comparison,
    pub value: MetricValue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Info,
    Warning,
    Critical,
}

/// Identity, policy and measured evidence are inherited from the enclosing
/// check and table assessment, avoiding contradictory duplicate identifiers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub severity: Severity,
    pub observation: String,
    pub thresholds: Vec<Threshold>,
    pub likely_impact: String,
    pub recommendation: String,
    pub limitations: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyReference {
    pub id: String,
    /// Version or content fingerprint of the effective policy, including overrides.
    pub revision: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckContext {
    pub rule_id: String,
    pub rule_version: String,
    pub policy: PolicyReference,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanErrorKind {
    AccessDenied,
    NotFound,
    InvalidTable,
    UnsupportedFeature,
    Io,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanError {
    pub kind: ScanErrorKind,
    /// Caller-sanitized diagnostic; do not include credentials or raw SDK dumps.
    pub message: String,
}

impl fmt::Display for ScanError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:?}: {}", self.kind, self.message)
    }
}

impl Error for ScanError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckOutcome {
    Passed,
    Findings,
    NotAssessed(UnavailableMetadata),
    Partial { reason: String },
    Error(DiagnosticError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContractError {
    MissingEvidence,
    IncompleteEvidence,
    MissingReason,
}

impl fmt::Display for ContractError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::MissingEvidence => "an assessed check requires collected evidence",
            Self::IncompleteEvidence => "a completed check requires complete evidence",
            Self::MissingReason => "an incomplete check requires a nonempty reason",
        })
    }
}

impl Error for ContractError {}

/// Constructors keep coverage separate from severity and prevent an absent or
/// partial measurement from producing a completed pass. Rules remain responsible
/// for declaring all required evidence and correctly interpreting its values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckAssessment {
    context: CheckContext,
    outcome: CheckOutcome,
    evidence: Vec<Evidence>,
    findings: Vec<Finding>,
}

impl CheckAssessment {
    /// A complete evaluation passes only when no findings were produced.
    pub fn completed(
        context: CheckContext,
        evidence: Vec<Evidence>,
        findings: Vec<Finding>,
    ) -> Result<Self, ContractError> {
        if evidence.is_empty() {
            return Err(ContractError::MissingEvidence);
        }
        if evidence
            .iter()
            .any(|item| item.value.coverage() != Coverage::Complete)
        {
            return Err(ContractError::IncompleteEvidence);
        }
        let outcome = if findings.is_empty() {
            CheckOutcome::Passed
        } else {
            CheckOutcome::Findings
        };
        Ok(Self {
            context,
            outcome,
            evidence,
            findings,
        })
    }

    /// A partial evaluation can retain useful findings, but never becomes a pass
    /// even when the collected subset contains no issues.
    pub fn partial(
        context: CheckContext,
        evidence: Vec<Evidence>,
        findings: Vec<Finding>,
        reason: String,
    ) -> Result<Self, ContractError> {
        if reason.trim().is_empty() {
            return Err(ContractError::MissingReason);
        }
        if !evidence
            .iter()
            .any(|item| item.value.collected_value().is_some())
        {
            return Err(ContractError::MissingEvidence);
        }
        Ok(Self {
            context,
            outcome: CheckOutcome::Partial { reason },
            evidence,
            findings,
        })
    }

    pub fn not_assessed(
        context: CheckContext,
        unavailable: UnavailableMetadata,
    ) -> Result<Self, ContractError> {
        if unavailable.detail.trim().is_empty() {
            return Err(ContractError::MissingReason);
        }
        Ok(Self {
            context,
            outcome: CheckOutcome::NotAssessed(unavailable),
            evidence: Vec::new(),
            findings: Vec::new(),
        })
    }

    pub fn failed(context: CheckContext, error: DiagnosticError) -> Self {
        Self {
            context,
            outcome: CheckOutcome::Error(error),
            evidence: Vec::new(),
            findings: Vec::new(),
        }
    }

    pub fn context(&self) -> &CheckContext {
        &self.context
    }

    pub fn outcome(&self) -> &CheckOutcome {
        &self.outcome
    }

    pub fn evidence(&self) -> &[Evidence] {
        &self.evidence
    }

    pub fn findings(&self) -> &[Finding] {
        &self.findings
    }
}

impl AsRef<CheckAssessment> for CheckAssessment {
    fn as_ref(&self) -> &CheckAssessment {
        self
    }
}

/// A table outcome can carry bare assessments or rule results with typed details.
/// A source-loading failure has no snapshot or executed checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableAssessment<C = CheckAssessment> {
    Assessed {
        snapshot: SnapshotIdentity,
        checks: Vec<C>,
    },
    Failed {
        table: TableIdentity,
        error: ScanError,
        /// Selected policies that could not run because no snapshot was loaded.
        skipped_checks: Vec<CheckContext>,
    },
}

/// In-memory assessment envelope. This is not a serialized report schema.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanAssessment<C = CheckAssessment> {
    model_version: u32,
    tool_version: String,
    /// Explicit caller-provided evaluation time, separate from metadata collection.
    pub assessed_at: UnixMillis,
    /// One entry per requested table, including failures and unassessed checks.
    /// An empty list or a table with no checks does not imply a healthy scan.
    pub tables: Vec<TableAssessment<C>>,
}

impl<C> ScanAssessment<C> {
    pub fn new(assessed_at: UnixMillis, tables: Vec<TableAssessment<C>>) -> Self {
        Self {
            model_version: MODEL_VERSION,
            tool_version: env!("CARGO_PKG_VERSION").into(),
            assessed_at,
            tables,
        }
    }

    pub fn model_version(&self) -> u32 {
        self.model_version
    }

    pub fn tool_version(&self) -> &str {
        &self.tool_version
    }
}
