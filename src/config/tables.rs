use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{ConfigError, encode_path, paths, wire::object};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableInput {
    id: String,
    source: TableSource,
}

impl TableInput {
    /// Config-scoped identifier, independent of the adapter's table identity.
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn source(&self) -> &TableSource {
        &self.source
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableSource {
    LocalDelta { path: PathBuf },
}

#[derive(Deserialize, Serialize)]
#[serde(transparent)]
pub(super) struct TableFile(#[serde(deserialize_with = "object")] TableFields);

#[derive(Deserialize, Serialize)]
#[serde(tag = "source", rename_all = "snake_case", deny_unknown_fields)]
enum TableFields {
    LocalDelta { id: String, path: String },
}

impl TryFrom<&TableInput> for TableFile {
    type Error = ConfigError;

    fn try_from(table: &TableInput) -> Result<Self, Self::Error> {
        match table.source() {
            TableSource::LocalDelta { path } => Ok(Self(TableFields::LocalDelta {
                id: table.id.clone(),
                path: encode_path(path)?,
            })),
        }
    }
}

pub(super) fn validate_tables(
    files: Vec<TableFile>,
    base: &Path,
) -> Result<Vec<TableInput>, ConfigError> {
    if files.is_empty() {
        return Err(ConfigError::field("tables", "Select at least one table"));
    }
    let tables: Vec<_> = files.into_iter().enumerate().map(|(index, file)| {
            let TableFields::LocalDelta { id, path } = file.0;
        if !valid_id(&id) {
            return Err(ConfigError::table(index, "id", "Start with an ASCII letter or digit and use only ASCII letters, digits, dots, underscores or hyphens"));
        }
        let path = paths::resolve(&path, base).map_err(|reason| ConfigError::table(index, "path", reason))?;
        Ok(TableInput { id, source: TableSource::LocalDelta { path } })
    }).collect::<Result<_, _>>()?;
    let mut ids = HashSet::new();
    let mut paths = HashSet::new();
    for (index, table) in tables.iter().enumerate() {
        if !ids.insert(table.id()) {
            return Err(ConfigError::table(
                index,
                "id",
                "Each selected table must have a unique ID",
            ));
        }
        let TableSource::LocalDelta { path } = table.source();
        if !paths.insert(path) {
            return Err(ConfigError::table(
                index,
                "path",
                "The resolved table path is already selected",
            ));
        }
    }
    Ok(tables)
}

fn valid_id(id: &str) -> bool {
    id.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
}
