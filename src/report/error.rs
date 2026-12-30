use std::{error::Error, fmt};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportError {
    TargetCountMismatch,
    InvalidSourceId { table_index: usize },
    SchemaSnapshotMismatch { table_index: usize },
    InvalidJson { line: usize, column: usize },
    MissingSchemaVersion,
    UnsupportedSchemaVersion(u64),
    InvalidShape,
    InvalidOutcome,
    InvalidFindingReferences,
    Encode,
}

impl From<serde_json::Error> for ReportError {
    fn from(value: serde_json::Error) -> Self {
        Self::InvalidJson {
            line: value.line(),
            column: value.column(),
        }
    }
}

impl fmt::Display for ReportError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TargetCountMismatch => {
                out.write_str("Supply one report target per table result, in request order")
            }
            Self::InvalidSourceId { table_index } => write!(
                out,
                "Table index {table_index} needs a public source ID made of ASCII letters, digits, dots, underscores or hyphens"
            ),
            Self::SchemaSnapshotMismatch { table_index } => write!(
                out,
                "Schema input at table index {table_index} must come from the loaded snapshot"
            ),
            Self::InvalidJson { line, column } => {
                write!(out, "Invalid report JSON at line {line}, column {column}")
            }
            Self::MissingSchemaVersion => {
                out.write_str("Report schema_version must be an unsigned integer")
            }
            Self::UnsupportedSchemaVersion(version) => {
                write!(out, "Unsupported report schema version {version}")
            }
            Self::InvalidShape => {
                out.write_str("Report JSON does not match the version 1 field shapes")
            }
            Self::InvalidOutcome => {
                out.write_str("Report outcome is inconsistent with its evidence or findings")
            }
            Self::InvalidFindingReferences => {
                out.write_str("Report finding order must reference each finding exactly once")
            }
            Self::Encode => out.write_str("Could not encode the report as JSON"),
        }
    }
}

impl Error for ReportError {}
