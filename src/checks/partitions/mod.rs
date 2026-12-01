//! Identity-partition layout diagnostics over normalized metadata only.

mod evaluate;
mod evidence;
mod metrics;
mod policy;
mod profile;

use std::error::Error;
use std::fmt;

use crate::model::{CheckAssessment, ContractError, Metadata, SnapshotIdentity};

use super::file_sizes::FileSizeError;

pub use evaluate::evaluate_partitions;
pub use metrics::{PartitionKey, PartitionProfile, PartitionStats};
pub use policy::{ImbalanceTrigger, PartitionPolicy, PolicyError};
pub use profile::profile_partitions;

pub const RULE_ID: &str = "layout.partitions";
pub const RULE_VERSION: &str = "1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartitionEvaluation {
    pub snapshot: SnapshotIdentity,
    pub profile: Metadata<PartitionProfile>,
    pub assessment: CheckAssessment,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartitionError {
    Inventory(FileSizeError),
    InvalidColumns,
    PartitionKeysMismatch,
    Contract(ContractError),
}

impl fmt::Display for PartitionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Inventory(error) => error.fmt(formatter),
            Self::InvalidColumns => formatter
                .write_str("Partition column declarations must contain unique, nonempty names"),
            Self::PartitionKeysMismatch => formatter.write_str(
                "A complete file partition map must contain exactly the declared columns",
            ),
            Self::Contract(error) => error.fmt(formatter),
        }
    }
}

impl Error for PartitionError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Inventory(error) => Some(error),
            Self::Contract(error) => Some(error),
            _ => None,
        }
    }
}

impl From<FileSizeError> for PartitionError {
    fn from(error: FileSizeError) -> Self {
        Self::Inventory(error)
    }
}

impl From<ContractError> for PartitionError {
    fn from(error: ContractError) -> Self {
        Self::Contract(error)
    }
}
