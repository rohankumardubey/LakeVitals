use std::num::NonZeroU64;

use serde::{Deserialize, Serialize};

use crate::{
    diagnostics::DiagnosticResult,
    disclosure::public_label,
    model::{
        CheckContext, CheckOutcome, Comparison, ContractError, DiagnosticError, Finding,
        MetricValue, Severity, Threshold,
    },
};

use super::{Integer, ReportDetails, ReportMetadata, ReportReason, ReportUnavailable};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReportCheck {
    pub context: ReportContext,
    pub outcome: ReportOutcome,
    pub evidence: Vec<ReportEvidence>,
    pub findings: Vec<ReportFinding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<ReportDetails>,
}

impl From<&DiagnosticResult> for ReportCheck {
    fn from(result: &DiagnosticResult) -> Self {
        let assessment = result.assessment();
        Self {
            context: assessment.context().into(),
            outcome: assessment.outcome().into(),
            evidence: assessment
                .evidence()
                .iter()
                .map(|item| ReportEvidence {
                    metric: item.metric.clone(),
                    value: ReportMetadata::project(&item.value, ReportMetric::from),
                    provenance: Provenance::project(
                        &assessment.context().rule_id,
                        &item.metric,
                        &item.provenance,
                    ),
                })
                .collect(),
            // Built-in rules construct finding prose without interpolating
            // source text. Preserve it for future renderers.
            findings: assessment.findings().iter().map(Into::into).collect(),
            details: result.details().map(Into::into),
        }
    }
}

impl ReportCheck {
    pub(super) fn consistent(&self) -> bool {
        let all_complete = || {
            !self.evidence.is_empty()
                && self
                    .evidence
                    .iter()
                    .all(|item| matches!(item.value, ReportMetadata::Complete { .. }))
        };
        match self.outcome {
            ReportOutcome::Passed => self.findings.is_empty() && all_complete(),
            ReportOutcome::Findings => !self.findings.is_empty() && all_complete(),
            ReportOutcome::Partial { .. } => self
                .evidence
                .iter()
                .any(|item| !matches!(item.value, ReportMetadata::Unavailable { .. })),
            ReportOutcome::NotAssessed { .. } => {
                self.evidence.is_empty() && self.findings.is_empty()
            }
            ReportOutcome::Error { .. } => {
                self.evidence.is_empty() && self.findings.is_empty() && self.details.is_none()
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReportContext {
    pub rule_id: Option<String>,
    pub rule_version: Option<String>,
    pub policy_id: Option<String>,
    pub policy_revision: Option<String>,
}

impl From<&CheckContext> for ReportContext {
    fn from(value: &CheckContext) -> Self {
        Self {
            rule_id: public_label(&value.rule_id),
            rule_version: public_label(&value.rule_version),
            policy_id: public_label(&value.policy.id),
            policy_revision: public_policy_revision(&value.policy.revision).map(str::to_owned),
        }
    }
}

pub(crate) fn public_policy_revision(value: &str) -> Option<&str> {
    let (version, settings) = value.split_once(';')?;
    let shape: &[&str] = match version {
        "small-files/v1" => &["cutoff", "min-count", "basis", "share", "severity"],
        "recency/v1" => &["cadence-ms", "grace-ms", "severity"],
        "partitions/v1" => &[
            "tiny-cutoff",
            "tiny-share",
            "min-partitions",
            "basis",
            "imbalance-share",
            "severity",
        ],
        _ => return None,
    };
    let mut parts = settings.split(';');
    for &expected in shape {
        let (key, setting) = parts.next()?.split_once('=')?;
        if key != expected {
            return None;
        }
        let valid = match key {
            "basis" => matches!(
                setting,
                "small_file_count_share"
                    | "small_file_byte_share"
                    | "largest_partition_file_share"
                    | "largest_partition_byte_share"
            ),
            "severity" => matches!(setting, "Info" | "Warning" | "Critical"),
            "cadence-ms" if setting == "none" => true,
            "share" | "tiny-share" | "imbalance-share" => setting
                .split_once('/')
                .is_some_and(|(n, d)| decimal(n) && decimal(d) && d != "0"),
            _ => decimal(setting),
        };
        if !valid {
            return None;
        }
    }
    parts.next().is_none().then_some(value)
}

fn decimal(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 20
        && value.bytes().all(|byte| byte.is_ascii_digit())
        && (value.len() == 1 || !value.starts_with('0'))
        && value.parse::<u64>().is_ok()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
pub enum ReportOutcome {
    Passed,
    Findings,
    NotAssessed { reason: ReportUnavailable },
    Partial { reason: ReportReason },
    Error { error: ReportRuleError },
}

impl From<&CheckOutcome> for ReportOutcome {
    fn from(value: &CheckOutcome) -> Self {
        match value {
            CheckOutcome::Passed => Self::Passed,
            CheckOutcome::Findings => Self::Findings,
            CheckOutcome::NotAssessed(reason) => Self::NotAssessed {
                reason: reason.into(),
            },
            CheckOutcome::Partial { reason } => Self::Partial {
                reason: ReportReason::from_detail(reason),
            },
            CheckOutcome::Error(error) => Self::Error {
                error: (*error).into(),
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "code", rename_all = "snake_case", deny_unknown_fields)]
pub enum ReportRuleError {
    DuplicateActivePath,
    InvalidPartitionColumns,
    PartitionKeysMismatch,
    FutureCommit { ahead_ms: Integer<u64> },
    ByteCountOverflow,
    FileCountOverflow,
    MissingEvidence,
    IncompleteEvidence,
    MissingReason,
}

impl From<DiagnosticError> for ReportRuleError {
    fn from(value: DiagnosticError) -> Self {
        match value {
            DiagnosticError::DuplicateActivePath => Self::DuplicateActivePath,
            DiagnosticError::InvalidPartitionColumns => Self::InvalidPartitionColumns,
            DiagnosticError::PartitionKeysMismatch => Self::PartitionKeysMismatch,
            DiagnosticError::FutureCommit { ahead_millis } => Self::FutureCommit {
                ahead_ms: Integer(ahead_millis),
            },
            DiagnosticError::ByteCountOverflow => Self::ByteCountOverflow,
            DiagnosticError::FileCountOverflow => Self::FileCountOverflow,
            DiagnosticError::Contract(ContractError::MissingEvidence) => Self::MissingEvidence,
            DiagnosticError::Contract(ContractError::IncompleteEvidence) => {
                Self::IncompleteEvidence
            }
            DiagnosticError::Contract(ContractError::MissingReason) => Self::MissingReason,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReportEvidence {
    pub metric: String,
    pub value: ReportMetadata<ReportMetric>,
    pub provenance: Provenance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provenance {
    ActiveFileMetadata,
    PartitionMetadata,
    AssessmentTime,
    CommitAge,
    EffectivePolicy,
    DeltaCommitTimestamp,
    DeltaInCommitTimestamp,
    Redacted,
}

impl Provenance {
    fn project(rule_id: &str, metric: &str, value: &str) -> Self {
        match (rule_id, metric, value) {
            (
                "layout.small-files",
                _,
                "NormalizedSnapshot.metadata.active_files; complete sizes only; no data-file reads",
            ) => Self::ActiveFileMetadata,
            (
                "layout.partitions",
                _,
                "NormalizedSnapshot.metadata.partition_columns and active_files; observed groups with complete keys; bytes use complete sizes only; no data-file reads",
            ) => Self::PartitionMetadata,
            ("updates.recency", "commit_timestamp", value) => {
                Self::delta_commit(value).unwrap_or(Self::Redacted)
            }
            (
                "updates.recency",
                "assessment_timestamp",
                "Caller-supplied assessment instant; not snapshot collection time",
            ) => Self::AssessmentTime,
            (
                "updates.recency",
                "commit_age_millis",
                "Assessment timestamp minus complete commit timestamp",
            ) => Self::CommitAge,
            (
                "updates.recency",
                "expected_cadence_millis" | "grace_millis" | "maximum_age_millis",
                value,
            ) if value
                .strip_prefix("Effective policy: ")
                .and_then(public_policy_revision)
                .is_some() =>
            {
                Self::EffectivePolicy
            }
            _ => Self::Redacted,
        }
    }

    fn delta_commit(value: &str) -> Option<Self> {
        let (version, field) = value
            .strip_prefix("_delta_log/")?
            .split_once(".json:commitInfo.")?;
        if version.len() != 20 || !version.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        match field {
            "timestamp" => Some(Self::DeltaCommitTimestamp),
            "inCommitTimestamp" => Some(Self::DeltaInCommitTimestamp),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "unit", rename_all = "snake_case", deny_unknown_fields)]
pub enum ReportMetric {
    Count {
        value: Integer<u64>,
    },
    Bytes {
        value: Integer<u64>,
    },
    Ratio {
        numerator: Integer<u64>,
        denominator: Integer<NonZeroU64>,
    },
    TimestampUtcMs {
        value: Integer<i64>,
    },
    DurationMs {
        value: Integer<u64>,
    },
    TextRedacted,
}

impl From<&MetricValue> for ReportMetric {
    fn from(value: &MetricValue) -> Self {
        match value {
            MetricValue::Count(value) => Self::Count {
                value: Integer(*value),
            },
            MetricValue::Bytes(value) => Self::Bytes {
                value: Integer(*value),
            },
            MetricValue::Ratio {
                numerator,
                denominator,
            } => Self::Ratio {
                numerator: Integer(*numerator),
                denominator: Integer(*denominator),
            },
            MetricValue::Timestamp(value) => Self::TimestampUtcMs {
                value: Integer(value.0),
            },
            MetricValue::DurationMillis(value) => Self::DurationMs {
                value: Integer(*value),
            },
            MetricValue::Text(_) => Self::TextRedacted,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReportFinding {
    pub severity: ReportSeverity,
    pub observation: String,
    pub thresholds: Vec<ReportThreshold>,
    pub likely_impact: String,
    pub recommendation: String,
    pub limitations: Vec<String>,
}

impl From<&Finding> for ReportFinding {
    fn from(value: &Finding) -> Self {
        Self {
            severity: match value.severity {
                Severity::Info => ReportSeverity::Info,
                Severity::Warning => ReportSeverity::Warning,
                Severity::Critical => ReportSeverity::Critical,
            },
            observation: value.observation.clone(),
            thresholds: value.thresholds.iter().map(Into::into).collect(),
            likely_impact: value.likely_impact.clone(),
            recommendation: value.recommendation.clone(),
            limitations: value.limitations.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReportSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReportThreshold {
    pub metric: String,
    pub comparison: ReportComparison,
    pub value: ReportMetric,
}

impl From<&Threshold> for ReportThreshold {
    fn from(value: &Threshold) -> Self {
        Self {
            metric: value.metric.clone(),
            comparison: match value.comparison {
                Comparison::LessThan => ReportComparison::LessThan,
                Comparison::LessThanOrEqual => ReportComparison::LessThanOrEqual,
                Comparison::Equal => ReportComparison::Equal,
                Comparison::GreaterThanOrEqual => ReportComparison::GreaterThanOrEqual,
                Comparison::GreaterThan => ReportComparison::GreaterThan,
            },
            value: (&value.value).into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReportComparison {
    LessThan,
    LessThanOrEqual,
    Equal,
    GreaterThanOrEqual,
    GreaterThan,
}
