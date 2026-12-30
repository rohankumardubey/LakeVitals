use std::{fmt, io};

/// Config errors contain only trusted field names, entry indexes and locations.
/// Raw parser and file errors can contain private config values or paths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigError {
    Read(io::ErrorKind),
    Json {
        line: usize,
        column: usize,
        invalid_data: bool,
    },
    UnsupportedVersion,
    Invalid {
        field: &'static str,
        entry: Option<usize>,
        reason: &'static str,
    },
    Encode,
}

impl ConfigError {
    pub(super) fn field(field: &'static str, reason: &'static str) -> Self {
        Self::Invalid {
            field,
            entry: None,
            reason,
        }
    }

    pub(super) fn table(entry: usize, field: &'static str, reason: &'static str) -> Self {
        Self::Invalid {
            field,
            entry: Some(entry),
            reason,
        }
    }
}

impl From<serde_json::Error> for ConfigError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json {
            line: error.line(),
            column: error.column(),
            invalid_data: error.is_data(),
        }
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(kind) => write!(out, "Could not read the configuration file ({kind})"),
            Self::Json { line, column, invalid_data } => {
                let message = if *invalid_data {
                    "Invalid configuration field or value. Check for unknown or repeated fields, missing required settings, and incorrect value types"
                } else {
                    "Malformed JSON"
                };
                write!(out, "{message} (line {line}, column {column})")
            }
            Self::UnsupportedVersion => {
                out.write_str("Unsupported configuration version. Set version to 1 after updating the file to the version 1 schema")
            }
            Self::Invalid { field, entry: Some(index), reason } => {
                write!(out, "Invalid tables[{index}].{field}: {reason}")
            }
            Self::Invalid { field, entry: None, reason } => {
                write!(out, "Invalid {field}: {reason}")
            }
            Self::Encode => out.write_str("Could not encode the validated configuration as UTF-8 JSON"),
        }
    }
}

impl std::error::Error for ConfigError {}
