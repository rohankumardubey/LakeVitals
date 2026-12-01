//! Deterministic commit-recency diagnostics with an explicit table cadence.
//!
//! Commit timestamps do not measure event-time freshness. See decision 0005 for
//! threshold boundaries, incomplete evidence and future timestamp semantics.

mod evaluate;
mod evidence;
mod policy;

use std::error::Error;
use std::fmt;

use crate::model::{CheckAssessment, ContractError, Metadata, SnapshotIdentity, UnixMillis};

pub use evaluate::evaluate_update_recency;
pub use policy::{PolicyError, RecencyPolicy};

pub const RULE_ID: &str = "updates.recency";
pub const RULE_VERSION: &str = "1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecencyEvaluation {
    pub snapshot: SnapshotIdentity,
    pub assessed_at: UnixMillis,
    /// Only complete, nonfuture commit timestamps yield a definitive age.
    pub age_millis: Metadata<u64>,
    pub assessment: CheckAssessment,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecencyError {
    /// Grace affects lateness only; it never permits a future commit timestamp.
    FutureCommit {
        ahead_millis: u64,
    },
    Contract(ContractError),
}

impl fmt::Display for RecencyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FutureCommit { ahead_millis } => write!(
                formatter,
                "Commit timestamp is {ahead_millis} ms after assessment time; review the supplied time and source clock"
            ),
            Self::Contract(error) => error.fmt(formatter),
        }
    }
}

impl Error for RecencyError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::FutureCommit { .. } => None,
            Self::Contract(error) => Some(error),
        }
    }
}

impl From<ContractError> for RecencyError {
    fn from(error: ContractError) -> Self {
        Self::Contract(error)
    }
}
