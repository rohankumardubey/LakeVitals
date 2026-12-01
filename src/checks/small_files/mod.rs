//! Small-file layout diagnostics with explicit, workload-dependent policies.

mod evaluate;
mod evidence;
mod policy;

use std::error::Error;
use std::fmt;

use crate::model::{CheckAssessment, ContractError, Metadata, SnapshotIdentity};

use super::file_sizes::{FileSizeError, FileSizeProfile};

pub use evaluate::evaluate_small_files;
pub use policy::{PolicyError, RatioTrigger, SmallFilePolicy};

pub const RULE_ID: &str = "layout.small-files";
pub const RULE_VERSION: &str = "1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmallFileEvaluation {
    pub snapshot: SnapshotIdentity,
    pub profile: Metadata<FileSizeProfile>,
    pub assessment: CheckAssessment,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmallFileError {
    Profile(FileSizeError),
    Contract(ContractError),
}

impl fmt::Display for SmallFileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Profile(error) => error.fmt(formatter),
            Self::Contract(error) => error.fmt(formatter),
        }
    }
}

impl Error for SmallFileError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(match self {
            Self::Profile(error) => error,
            Self::Contract(error) => error,
        })
    }
}

impl From<FileSizeError> for SmallFileError {
    fn from(error: FileSizeError) -> Self {
        Self::Profile(error)
    }
}

impl From<ContractError> for SmallFileError {
    fn from(error: ContractError) -> Self {
        Self::Contract(error)
    }
}
