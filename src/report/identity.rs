use serde::{Deserialize, Serialize};

use crate::model::{SnapshotIdentity, TableFormat, TableIdentity};

use super::Integer;

/// Public alias for a source instance. Callers must supply a non-secret label
/// independent of connection details, especially when reusing one adapter.
#[derive(Debug, Clone, Copy)]
pub struct ReportTarget<'a> {
    pub(super) source_id: &'a str,
    pub(super) snapshot: Option<&'a crate::model::NormalizedSnapshot>,
}

impl<'a> ReportTarget<'a> {
    pub fn new(source_id: &'a str) -> Self {
        Self {
            source_id,
            snapshot: None,
        }
    }

    /// Include normalized schema for a matching loaded snapshot. The caller
    /// should opt in only if the column identifiers can be shared.
    pub fn with_schema_from(mut self, snapshot: &'a crate::model::NormalizedSnapshot) -> Self {
        self.snapshot = Some(snapshot);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReportIdentity {
    pub source_id: String,
    /// Null means the identifier could not be exported in its safe label form.
    pub table_id: Option<String>,
    pub format: ReportFormat,
}

impl ReportIdentity {
    pub(super) fn project(source_id: &str, table: &TableIdentity) -> Self {
        Self {
            source_id: source_id.into(),
            table_id: public_label(&table.id),
            format: match table.format {
                TableFormat::Delta => ReportFormat::Delta,
                TableFormat::Iceberg => ReportFormat::Iceberg,
                TableFormat::Other(_) => ReportFormat::Other,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReportFormat {
    Delta,
    Iceberg,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReportRevision {
    pub revision: Option<String>,
    pub collected_at_utc_ms: Integer<i64>,
    pub adapter_name: Option<String>,
    pub adapter_version: Option<String>,
}

impl From<&SnapshotIdentity> for ReportRevision {
    fn from(value: &SnapshotIdentity) -> Self {
        Self {
            revision: public_label(&value.revision),
            collected_at_utc_ms: Integer(value.collected_at.0),
            adapter_name: public_label(&value.adapter.name),
            adapter_version: public_version(&value.adapter.version),
        }
    }
}

// Reject raw paths, URLs, credential assignments and control characters.
// Callers/adapters still own classification of opaque, syntactically safe IDs.
pub(super) fn is_public_label(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 256
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
        && value.bytes().any(|byte| byte.is_ascii_alphanumeric())
}

pub(super) fn public_label(value: &str) -> Option<String> {
    is_public_label(value).then(|| value.to_owned())
}

fn public_version(value: &str) -> Option<String> {
    // Adapter versions may include a SemVer build suffix, such as a kernel version.
    let valid = match value.split_once('+') {
        Some((version, build)) => {
            value.len() <= 256 && is_public_label(version) && is_public_label(build)
        }
        None => is_public_label(value),
    };
    valid.then(|| value.to_owned())
}
