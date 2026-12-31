use std::fmt;

use super::super::{
    Provenance, ReportComparison, ReportFormat, ReportMetric, ReportOutcome, ReportReason,
    ReportRuleError, ReportSeverity, ReportUnavailable, SourceErrorCode, UnavailableCode,
};

pub(super) fn outcome(value: ReportOutcome) -> (&'static str, &'static str) {
    match value {
        ReportOutcome::Passed => ("Passed", "neutral"),
        ReportOutcome::Findings => ("Findings", "warning"),
        ReportOutcome::NotAssessed { .. } => ("Not assessed", "pill"),
        ReportOutcome::Partial { .. } => ("Partial", "warning"),
        ReportOutcome::Error { .. } => ("Error", "critical"),
    }
}

pub(super) fn severity(value: ReportSeverity) -> (&'static str, &'static str) {
    match value {
        ReportSeverity::Critical => ("Critical", "critical"),
        ReportSeverity::Warning => ("Warning", "warning"),
        ReportSeverity::Info => ("Info", "neutral"),
    }
}

pub(super) fn format(value: ReportFormat) -> &'static str {
    match value {
        ReportFormat::Delta => "Delta Lake",
        ReportFormat::Iceberg => "Apache Iceberg",
        ReportFormat::Other => "Other format",
    }
}

pub(super) fn source_error(value: SourceErrorCode) -> &'static str {
    match value {
        SourceErrorCode::AccessDenied => "Source metadata access was denied.",
        SourceErrorCode::NotFound => "The source table could not be found.",
        SourceErrorCode::InvalidTable => "The source metadata is invalid or incomplete.",
        SourceErrorCode::UnsupportedFeature => "The source uses an unsupported table feature.",
        SourceErrorCode::Io => "The source metadata could not be read.",
    }
}

pub(super) const fn reason(value: ReportReason) -> &'static str {
    match value {
        ReportReason::Unpartitioned => "The table is not partitioned.",
        ReportReason::CadenceNotConfigured => "No expected commit cadence was configured.",
        ReportReason::NoCompleteCommitTimestamp => "A complete commit timestamp is required.",
        ReportReason::InsufficientPartitions => {
            "The observed partition count is below the policy minimum."
        }
        ReportReason::NoMeasuredBytes => "A byte-share check requires a nonzero byte total.",
        ReportReason::IncompleteFileSizes => "File sizes or inventory coverage are incomplete.",
        ReportReason::IncompletePartitionLayout => {
            "Partition keys, file sizes or inventory coverage are incomplete."
        }
        ReportReason::Redacted => "Additional detail was withheld from the report.",
    }
}

pub(super) struct Unavailable(pub ReportUnavailable);

impl fmt::Display for Unavailable {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self.0.code {
            UnavailableCode::NotCollected => "Not collected",
            UnavailableCode::Missing => "Missing",
            UnavailableCode::Unsupported => "Unsupported",
            UnavailableCode::Inaccessible => "Inaccessible",
        };
        write!(out, "{label}. {}", reason(self.0.detail))
    }
}

pub(super) struct RuleError(pub ReportRuleError);

impl fmt::Display for RuleError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self.0 {
            ReportRuleError::DuplicateActivePath => {
                "The active file inventory contains duplicate paths."
            }
            ReportRuleError::InvalidPartitionColumns => {
                "The partition column declarations are invalid."
            }
            ReportRuleError::PartitionKeysMismatch => {
                "The file partition keys do not match the declaration."
            }
            ReportRuleError::FutureCommit { ahead_ms } => {
                return write!(
                    out,
                    "The commit timestamp is {} ms after the assessment time.",
                    ahead_ms.0
                );
            }
            ReportRuleError::ByteCountOverflow => "The byte total exceeds the supported range.",
            ReportRuleError::FileCountOverflow => "The file count exceeds the supported range.",
            ReportRuleError::MissingEvidence => "The check did not produce required evidence.",
            ReportRuleError::IncompleteEvidence => {
                "The check could not establish complete evidence."
            }
            ReportRuleError::MissingReason => {
                "The check did not identify why evidence was unavailable."
            }
        })
    }
}

pub(super) fn provenance(value: Provenance) -> &'static str {
    match value {
        Provenance::ActiveFileMetadata => "Active file metadata",
        Provenance::PartitionMetadata => "Partition metadata",
        Provenance::AssessmentTime => "Assessment time",
        Provenance::CommitAge => "Commit age calculation",
        Provenance::EffectivePolicy => "Effective policy",
        Provenance::DeltaCommitTimestamp => "Delta commit timestamp",
        Provenance::DeltaInCommitTimestamp => "Delta in-commit timestamp",
        Provenance::Redacted => "Withheld",
    }
}

pub(super) fn comparison(value: ReportComparison) -> &'static str {
    match value {
        ReportComparison::LessThan => "Less than",
        ReportComparison::LessThanOrEqual => "At most",
        ReportComparison::Equal => "Equal to",
        ReportComparison::GreaterThanOrEqual => "At least",
        ReportComparison::GreaterThan => "Greater than",
    }
}

pub(super) struct Metric<'a>(pub &'a ReportMetric);

impl fmt::Display for Metric<'_> {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            ReportMetric::Count { value } => write!(out, "{} count", value.0),
            ReportMetric::Bytes { value } => write!(out, "{} bytes", value.0),
            ReportMetric::Ratio {
                numerator,
                denominator,
            } => write!(out, "{} / {}", numerator.0, denominator.0),
            ReportMetric::TimestampUtcMs { value } => {
                write!(out, "{} ms since Unix epoch (UTC)", value.0)
            }
            ReportMetric::DurationMs { value } => write!(out, "{} ms", value.0),
            ReportMetric::TextRedacted => out.write_str("Text withheld"),
        }
    }
}
