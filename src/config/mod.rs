//! Versioned scan configuration and validated policies.
//!
//! Loading reads the configuration file only. Callers own source access,
//! execution and report publication.

mod error;
mod output;
mod paths;
mod rules;
mod tables;
mod wire;

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

pub use crate::diagnostics::RulePolicies;
pub use error::ConfigError;
use output::OutputFile;
pub use output::OutputPreferences;
use rules::RulesFile;
use tables::{TableFile, validate_tables};
pub use tables::{TableInput, TableSource};
use wire::{decode, object};

pub const CONFIG_VERSION: u64 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanConfig {
    tables: Vec<TableInput>,
    rules: RulePolicies,
    output: OutputPreferences,
}

impl ScanConfig {
    /// Read one UTF-8 JSON file. Relative paths in it use the file's directory.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, ConfigError> {
        let path = std::path::absolute(path).map_err(|error| ConfigError::Read(error.kind()))?;
        let directory = path.parent().ok_or_else(|| {
            ConfigError::field("configuration path", "Specify a configuration filename")
        })?;
        let input = fs::read_to_string(&path).map_err(|error| ConfigError::Read(error.kind()))?;
        Self::from_json(&input, directory)
    }

    /// Parse without filesystem access. `base_directory` must be absolute.
    pub fn from_json(input: &str, base_directory: &Path) -> Result<Self, ConfigError> {
        #[derive(Deserialize)]
        struct VersionHeader {
            version: u64,
        }

        if !base_directory.is_absolute() {
            return Err(ConfigError::field(
                "base directory",
                "Use an absolute directory path",
            ));
        }
        let header: VersionHeader = decode(input)?;
        if header.version != CONFIG_VERSION {
            return Err(ConfigError::UnsupportedVersion);
        }
        let file: ConfigFile = decode(input)?;
        let tables = validate_tables(file.tables, base_directory)?;
        let rules = file.rules.try_into()?;
        let output = file.output.validate(base_directory, &tables)?;
        Ok(Self {
            tables,
            rules,
            output,
        })
    }

    /// Serialize the effective settings with resolved absolute paths.
    /// The output contains the configured locations and is intended as config,
    /// not as a sanitized diagnostic.
    pub fn to_json(&self) -> Result<String, ConfigError> {
        let file = ConfigFile {
            version: CONFIG_VERSION,
            tables: self
                .tables
                .iter()
                .map(TableFile::try_from)
                .collect::<Result<_, _>>()?,
            rules: RulesFile::try_from(&self.rules)?,
            output: OutputFile::try_from(&self.output)?,
        };
        serde_json::to_string_pretty(&file).map_err(|_| ConfigError::Encode)
    }

    /// Explicit table inputs in the order they appear in the file.
    pub fn tables(&self) -> &[TableInput] {
        &self.tables
    }

    pub fn rules(&self) -> &RulePolicies {
        &self.rules
    }

    pub fn output(&self) -> &OutputPreferences {
        &self.output
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ConfigFile {
    version: u64,
    tables: Vec<TableFile>,
    #[serde(deserialize_with = "object")]
    rules: RulesFile,
    #[serde(
        default,
        deserialize_with = "object",
        skip_serializing_if = "OutputFile::is_empty"
    )]
    output: OutputFile,
}

fn encode_path(path: &Path) -> Result<String, ConfigError> {
    path.to_str()
        .filter(|value| !value.chars().any(char::is_control))
        .map(str::to_owned)
        .ok_or(ConfigError::Encode)
}
