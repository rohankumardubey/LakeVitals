use crate::{
    checks::{
        file_sizes::FileSizeError, partitions::PartitionError, recency::RecencyError,
        small_files::SmallFileError,
    },
    model::DiagnosticError,
};

impl From<FileSizeError> for DiagnosticError {
    fn from(error: FileSizeError) -> Self {
        match error {
            FileSizeError::ByteCountOverflow => Self::ByteCountOverflow,
            FileSizeError::FileCountOverflow => Self::FileCountOverflow,
            FileSizeError::DuplicatePath => Self::DuplicateActivePath,
        }
    }
}

impl From<SmallFileError> for DiagnosticError {
    fn from(error: SmallFileError) -> Self {
        match error {
            SmallFileError::Profile(error) => error.into(),
            SmallFileError::Contract(error) => Self::Contract(error),
        }
    }
}

impl From<RecencyError> for DiagnosticError {
    fn from(error: RecencyError) -> Self {
        match error {
            RecencyError::FutureCommit { ahead_millis } => Self::FutureCommit { ahead_millis },
            RecencyError::Contract(error) => Self::Contract(error),
        }
    }
}

impl From<PartitionError> for DiagnosticError {
    fn from(error: PartitionError) -> Self {
        match error {
            PartitionError::Inventory(error) => error.into(),
            PartitionError::InvalidColumns => Self::InvalidPartitionColumns,
            PartitionError::PartitionKeysMismatch => Self::PartitionKeysMismatch,
            PartitionError::Contract(error) => Self::Contract(error),
        }
    }
}
