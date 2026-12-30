use std::num::NonZeroU64;

use serde::{Deserialize, Serialize};

use crate::checks::{
    partitions::{ImbalanceTrigger, PartitionPolicy, PolicyError as PartitionError},
    ratio::Ratio,
    recency::{PolicyError as RecencyError, RecencyPolicy},
    small_files::{RatioTrigger, SmallFilePolicy},
};
use crate::model::Severity;

use super::{
    ConfigError,
    wire::{enum_string, object, present_object},
};

const SMALL_FILES_ID: &str = "config.small-files";
const RECENCY_ID: &str = "config.recency";
const PARTITIONS_ID: &str = "config.partitions";

/// Selected policies. An omitted rule has no effective policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RulePolicies {
    small_files: Option<SmallFilePolicy>,
    recency: Option<RecencyPolicy>,
    partitions: Option<PartitionPolicy>,
}

impl RulePolicies {
    pub fn small_files(&self) -> Option<&SmallFilePolicy> {
        self.small_files.as_ref()
    }

    pub fn recency(&self) -> Option<&RecencyPolicy> {
        self.recency.as_ref()
    }

    pub fn partitions(&self) -> Option<&PartitionPolicy> {
        self.partitions.as_ref()
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RulesFile {
    #[serde(
        default,
        deserialize_with = "present_object",
        skip_serializing_if = "Option::is_none"
    )]
    small_files: Option<SmallFilesFile>,
    #[serde(
        default,
        deserialize_with = "present_object",
        skip_serializing_if = "Option::is_none"
    )]
    recency: Option<RecencyFile>,
    #[serde(
        default,
        deserialize_with = "present_object",
        skip_serializing_if = "Option::is_none"
    )]
    partitions: Option<PartitionsFile>,
}

impl TryFrom<RulesFile> for RulePolicies {
    type Error = ConfigError;

    fn try_from(file: RulesFile) -> Result<Self, Self::Error> {
        let rules = Self {
            small_files: file.small_files.map(SmallFilesFile::validate).transpose()?,
            recency: file.recency.map(RecencyFile::validate).transpose()?,
            partitions: file.partitions.map(PartitionsFile::validate).transpose()?,
        };
        if rules.small_files.is_none() && rules.recency.is_none() && rules.partitions.is_none() {
            return Err(ConfigError::field(
                "rules",
                "Enable at least one diagnostic rule",
            ));
        }
        Ok(rules)
    }
}

impl TryFrom<&RulePolicies> for RulesFile {
    type Error = ConfigError;

    fn try_from(rules: &RulePolicies) -> Result<Self, Self::Error> {
        Ok(Self {
            small_files: rules.small_files().map(SmallFilesFile::from),
            recency: rules.recency().map(RecencyFile::try_from).transpose()?,
            partitions: rules.partitions().map(PartitionsFile::from),
        })
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SmallFilesFile {
    cutoff_bytes: u64,
    minimum_small_files: u64,
    #[serde(deserialize_with = "enum_string")]
    basis: Basis,
    #[serde(deserialize_with = "object")]
    minimum_share: RatioFile,
    #[serde(deserialize_with = "enum_string")]
    severity: SeverityFile,
}

impl SmallFilesFile {
    fn validate(self) -> Result<SmallFilePolicy, ConfigError> {
        let cutoff = positive(self.cutoff_bytes, "rules.small_files.cutoff_bytes")?;
        let count = positive(
            self.minimum_small_files,
            "rules.small_files.minimum_small_files",
        )?;
        let share = self
            .minimum_share
            .validate("rules.small_files.minimum_share.denominator")?;
        let trigger = match self.basis {
            Basis::Files => RatioTrigger::CountShare(share),
            Basis::Bytes => RatioTrigger::ByteShare(share),
        };
        SmallFilePolicy::new(SMALL_FILES_ID, cutoff, count, trigger, self.severity.into()).map_err(
            |_| {
                ConfigError::field(
                    "rules.small_files.minimum_share",
                    "Share must be between zero and one",
                )
            },
        )
    }
}

impl From<&SmallFilePolicy> for SmallFilesFile {
    fn from(policy: &SmallFilePolicy) -> Self {
        Self {
            cutoff_bytes: policy.cutoff_bytes().get(),
            minimum_small_files: policy.minimum_small_files().get(),
            basis: match policy.trigger() {
                RatioTrigger::CountShare(_) => Basis::Files,
                RatioTrigger::ByteShare(_) => Basis::Bytes,
            },
            minimum_share: policy.trigger().minimum().into(),
            severity: policy.severity().into(),
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct RecencyFile {
    expected_cadence_millis: u64,
    grace_millis: u64,
    #[serde(deserialize_with = "enum_string")]
    severity: SeverityFile,
}

impl RecencyFile {
    fn validate(self) -> Result<RecencyPolicy, ConfigError> {
        let cadence = positive(
            self.expected_cadence_millis,
            "rules.recency.expected_cadence_millis",
        )?;
        RecencyPolicy::new(
            RECENCY_ID,
            Some(cadence),
            self.grace_millis,
            self.severity.into(),
        )
        .map_err(|error| {
            let reason = match error {
                RecencyError::DeadlineOverflow => {
                    "Cadence plus grace exceeds the unsigned 64-bit millisecond range"
                }
                _ => "Invalid recency policy",
            };
            ConfigError::field("rules.recency", reason)
        })
    }
}

impl TryFrom<&RecencyPolicy> for RecencyFile {
    type Error = ConfigError;

    fn try_from(policy: &RecencyPolicy) -> Result<Self, Self::Error> {
        Ok(Self {
            expected_cadence_millis: policy
                .expected_cadence_millis()
                .ok_or(ConfigError::Encode)?
                .get(),
            grace_millis: policy.grace_millis(),
            severity: policy.severity().into(),
        })
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PartitionsFile {
    tiny_cutoff_bytes: u64,
    #[serde(deserialize_with = "object")]
    minimum_tiny_share: RatioFile,
    minimum_partitions: u64,
    #[serde(deserialize_with = "enum_string")]
    imbalance_basis: Basis,
    #[serde(deserialize_with = "object")]
    minimum_imbalance_share: RatioFile,
    #[serde(deserialize_with = "enum_string")]
    severity: SeverityFile,
}

impl PartitionsFile {
    fn validate(self) -> Result<PartitionPolicy, ConfigError> {
        let cutoff = positive(self.tiny_cutoff_bytes, "rules.partitions.tiny_cutoff_bytes")?;
        let count = positive(
            self.minimum_partitions,
            "rules.partitions.minimum_partitions",
        )?;
        let tiny = self
            .minimum_tiny_share
            .validate("rules.partitions.minimum_tiny_share.denominator")?;
        let imbalance = self
            .minimum_imbalance_share
            .validate("rules.partitions.minimum_imbalance_share.denominator")?;
        let trigger = match self.imbalance_basis {
            Basis::Files => ImbalanceTrigger::FileShare(imbalance),
            Basis::Bytes => ImbalanceTrigger::ByteShare(imbalance),
        };
        PartitionPolicy::new(
            PARTITIONS_ID,
            cutoff,
            tiny,
            count,
            trigger,
            self.severity.into(),
        )
        .map_err(|error| match error {
            PartitionError::TooFewPartitions => ConfigError::field(
                "rules.partitions.minimum_partitions",
                "Use a minimum of at least two partitions",
            ),
            PartitionError::ShareAboveOne if tiny.numerator() > tiny.denominator().get() => {
                ConfigError::field(
                    "rules.partitions.minimum_tiny_share",
                    "Share must be between zero and one",
                )
            }
            PartitionError::ShareAboveOne | PartitionError::ZeroImbalanceShare => {
                ConfigError::field(
                    "rules.partitions.minimum_imbalance_share",
                    "Share must be greater than zero and at most one",
                )
            }
            PartitionError::EmptyId => {
                ConfigError::field("rules.partitions", "Invalid partition policy")
            }
        })
    }
}

impl From<&PartitionPolicy> for PartitionsFile {
    fn from(policy: &PartitionPolicy) -> Self {
        Self {
            tiny_cutoff_bytes: policy.tiny_cutoff_bytes().get(),
            minimum_tiny_share: policy.minimum_tiny_share().into(),
            minimum_partitions: policy.minimum_partitions().get(),
            imbalance_basis: match policy.imbalance() {
                ImbalanceTrigger::FileShare(_) => Basis::Files,
                ImbalanceTrigger::ByteShare(_) => Basis::Bytes,
            },
            minimum_imbalance_share: policy.imbalance().minimum().into(),
            severity: policy.severity().into(),
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct RatioFile {
    numerator: u64,
    denominator: u64,
}

impl RatioFile {
    fn validate(self, denominator: &'static str) -> Result<Ratio, ConfigError> {
        Ok(Ratio::new(
            self.numerator,
            positive(self.denominator, denominator)?,
        ))
    }
}

impl From<Ratio> for RatioFile {
    fn from(ratio: Ratio) -> Self {
        Self {
            numerator: ratio.numerator(),
            denominator: ratio.denominator().get(),
        }
    }
}

fn positive(value: u64, field: &'static str) -> Result<NonZeroU64, ConfigError> {
    NonZeroU64::new(value).ok_or_else(|| ConfigError::field(field, "Use a positive integer"))
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Basis {
    Files,
    Bytes,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum SeverityFile {
    Info,
    Warning,
    Critical,
}

impl From<SeverityFile> for Severity {
    fn from(value: SeverityFile) -> Self {
        match value {
            SeverityFile::Info => Self::Info,
            SeverityFile::Warning => Self::Warning,
            SeverityFile::Critical => Self::Critical,
        }
    }
}

impl From<Severity> for SeverityFile {
    fn from(value: Severity) -> Self {
        match value {
            Severity::Info => Self::Info,
            Severity::Warning => Self::Warning,
            Severity::Critical => Self::Critical,
        }
    }
}
