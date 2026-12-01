use std::error::Error;
use std::fmt;
use std::num::NonZeroU64;

use crate::model::{CheckContext, PolicyReference, Severity};

use super::super::ratio::Ratio;
use super::{RULE_ID, RULE_VERSION};

/// Both concentrations are measured; one explicit basis determines imbalance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImbalanceTrigger {
    FileShare(Ratio),
    ByteShare(Ratio),
}

impl ImbalanceTrigger {
    pub fn minimum(self) -> Ratio {
        match self {
            Self::FileShare(value) | Self::ByteShare(value) => value,
        }
    }

    pub fn metric(self) -> &'static str {
        match self {
            Self::FileShare(_) => "largest_partition_file_share",
            Self::ByteShare(_) => "largest_partition_byte_share",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolicyError {
    EmptyId,
    TooFewPartitions,
    ShareAboveOne,
    ZeroImbalanceShare,
}

impl fmt::Display for PolicyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::EmptyId => "A partition policy needs a nonempty ID",
            Self::TooFewPartitions => {
                "Partition-layout evaluation requires a minimum of at least two partitions"
            }
            Self::ShareAboveOne => "Partition-share thresholds cannot exceed one",
            Self::ZeroImbalanceShare => "The minimum partition imbalance share must be positive",
        })
    }
}

impl Error for PolicyError {}

/// Explicit population thresholds; none are universal workload recommendations.
/// Tiny means bytes < cutoff. Tiny-share and imbalance equality trigger findings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartitionPolicy {
    id: String,
    tiny_cutoff_bytes: NonZeroU64,
    minimum_tiny_share: Ratio,
    minimum_partitions: NonZeroU64,
    imbalance: ImbalanceTrigger,
    severity: Severity,
}

impl PartitionPolicy {
    pub fn new(
        id: impl Into<String>,
        tiny_cutoff_bytes: NonZeroU64,
        minimum_tiny_share: Ratio,
        minimum_partitions: NonZeroU64,
        imbalance: ImbalanceTrigger,
        severity: Severity,
    ) -> Result<Self, PolicyError> {
        let id = id.into().trim().to_owned();
        if id.is_empty() {
            return Err(PolicyError::EmptyId);
        }
        if minimum_partitions.get() < 2 {
            return Err(PolicyError::TooFewPartitions);
        }
        for share in [minimum_tiny_share, imbalance.minimum()] {
            if share.numerator() > share.denominator().get() {
                return Err(PolicyError::ShareAboveOne);
            }
        }
        if imbalance.minimum().numerator() == 0 {
            return Err(PolicyError::ZeroImbalanceShare);
        }
        Ok(Self {
            id,
            tiny_cutoff_bytes,
            minimum_tiny_share,
            minimum_partitions,
            imbalance,
            severity,
        })
    }

    pub fn tiny_cutoff_bytes(&self) -> NonZeroU64 {
        self.tiny_cutoff_bytes
    }
    pub fn minimum_tiny_share(&self) -> Ratio {
        self.minimum_tiny_share
    }
    pub fn minimum_partitions(&self) -> NonZeroU64 {
        self.minimum_partitions
    }
    pub fn imbalance(&self) -> ImbalanceTrigger {
        self.imbalance
    }
    pub fn severity(&self) -> Severity {
        self.severity
    }

    pub fn context(&self) -> CheckContext {
        let (tiny_n, tiny_d) = self.minimum_tiny_share.reduced();
        let (imbalance_n, imbalance_d) = self.imbalance.minimum().reduced();
        CheckContext {
            rule_id: RULE_ID.into(),
            rule_version: RULE_VERSION.into(),
            policy: PolicyReference {
                id: self.id.clone(),
                revision: format!(
                    "partitions/v1;tiny-cutoff={};tiny-share={tiny_n}/{tiny_d};min-partitions={};basis={};imbalance-share={imbalance_n}/{imbalance_d};severity={:?}",
                    self.tiny_cutoff_bytes,
                    self.minimum_partitions,
                    self.imbalance.metric(),
                    self.severity
                ),
            },
        }
    }
}
