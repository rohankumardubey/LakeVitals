use serde::{Deserialize, Serialize};

use crate::{
    disclosure::{MAX_PUBLIC_LABEL_BYTES, is_public_label, public_label},
    model::{SnapshotIdentity, TableFormat, TableIdentity},
};

use super::Integer;

/// Public identity for a report table. Select a non-secret source ID and use
/// a table alias if the adapter's table ID has not been classified as public.
#[derive(Debug, Clone, Copy)]
pub struct ReportTarget<'a> {
    pub(super) source_id: &'a str,
    table_alias: Option<&'a str>,
    pub(super) snapshot: Option<&'a crate::model::NormalizedSnapshot>,
}

impl<'a> ReportTarget<'a> {
    pub fn new(source_id: &'a str) -> Self {
        Self {
            source_id,
            table_alias: None,
            snapshot: None,
        }
    }

    /// Use a caller-classified public alias instead of the adapter's table ID.
    /// Invalid aliases are withheld without falling back to the underlying ID.
    pub fn with_table_alias(mut self, alias: &'a str) -> Self {
        self.table_alias = Some(alias);
        self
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
    pub(super) fn project(target: &ReportTarget<'_>, table: &TableIdentity) -> Self {
        Self {
            source_id: target.source_id.into(),
            table_id: public_label(target.table_alias.unwrap_or(&table.id)),
            format: match table.format {
                TableFormat::Delta => ReportFormat::Delta,
                TableFormat::Iceberg => ReportFormat::Iceberg,
                TableFormat::Other(_) => ReportFormat::Other,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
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
            adapter_version: public_version(&value.adapter.version).map(str::to_owned),
        }
    }
}

pub(crate) fn public_version(value: &str) -> Option<&str> {
    // Adapter versions may include a SemVer build suffix, such as a kernel version.
    let valid = match value.split_once('+') {
        Some((version, build)) => {
            value.len() <= MAX_PUBLIC_LABEL_BYTES
                && is_public_label(version)
                && is_public_label(build)
        }
        None => is_public_label(value),
    };
    valid.then_some(value)
}
