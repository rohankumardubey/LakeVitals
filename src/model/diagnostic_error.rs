use std::{error::Error, fmt};

use super::ContractError;

/// Broad categories for evaluation and reporting. Source failures use
/// `ScanError` on the enclosing table. Policy validation happens before execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticErrorKind {
    InvalidInput,
    Arithmetic,
    Evaluation,
}

/// A rule failure with safe, typed details. No variant carries a path,
/// source error dump, or untrusted message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticError {
    DuplicateActivePath,
    InvalidPartitionColumns,
    PartitionKeysMismatch,
    FutureCommit { ahead_millis: u64 },
    ByteCountOverflow,
    FileCountOverflow,
    Contract(ContractError),
}

impl DiagnosticError {
    pub fn kind(self) -> DiagnosticErrorKind {
        match self {
            Self::DuplicateActivePath
            | Self::InvalidPartitionColumns
            | Self::PartitionKeysMismatch
            | Self::FutureCommit { .. } => DiagnosticErrorKind::InvalidInput,
            Self::ByteCountOverflow | Self::FileCountOverflow => DiagnosticErrorKind::Arithmetic,
            Self::Contract(_) => DiagnosticErrorKind::Evaluation,
        }
    }
}

impl fmt::Display for DiagnosticError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateActivePath => {
                out.write_str("The active inventory contains duplicate file paths")
            }
            Self::InvalidPartitionColumns => {
                out.write_str("Partition columns must be unique and nonempty")
            }
            Self::PartitionKeysMismatch => out.write_str(
                "A complete file partition map must contain exactly the declared columns",
            ),
            Self::FutureCommit { ahead_millis } => write!(
                out,
                "Commit timestamp is {ahead_millis} ms after assessment time. Review the supplied time and source clock"
            ),
            Self::ByteCountOverflow => {
                out.write_str("The measured byte total exceeds unsigned 64-bit capacity")
            }
            Self::FileCountOverflow => {
                out.write_str("An inventory count exceeds unsigned 64-bit capacity")
            }
            Self::Contract(error) => write!(
                out,
                "The rule could not produce a valid assessment: {error}"
            ),
        }
    }
}

impl Error for DiagnosticError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Contract(error) => Some(error),
            _ => None,
        }
    }
}
