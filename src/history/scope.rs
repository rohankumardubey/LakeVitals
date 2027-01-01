use std::{collections::BTreeMap, fmt};

use crate::{
    disclosure::is_public_label,
    report::{JsonReport, ReportFormat, ReportIdentity, ReportTable},
};

pub(super) type Scope<'a> = BTreeMap<(&'a str, &'a str, ReportFormat), &'a ReportTable>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopeError {
    Empty,
    MissingIdentity,
    DuplicateIdentity,
}

impl fmt::Display for ScopeError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::Empty => "No tables were requested in this run.",
            Self::MissingIdentity => {
                "Every requested table needs a public source ID and table alias."
            }
            Self::DuplicateIdentity => "A source, table alias and format appear more than once.",
        })
    }
}

impl std::error::Error for ScopeError {}

pub(super) fn index(report: &JsonReport) -> Result<Scope<'_>, ScopeError> {
    if report.tables().is_empty() {
        return Err(ScopeError::Empty);
    }
    let mut scope = BTreeMap::new();
    for table in report.tables() {
        let id = identity(table);
        let alias = id
            .table_id
            .as_deref()
            .filter(|alias| is_public_label(alias))
            .ok_or(ScopeError::MissingIdentity)?;
        if !is_public_label(&id.source_id) {
            return Err(ScopeError::MissingIdentity);
        }
        if scope
            .insert((id.source_id.as_str(), alias, id.format), table)
            .is_some()
        {
            return Err(ScopeError::DuplicateIdentity);
        }
    }
    Ok(scope)
}

pub(super) fn identity(table: &ReportTable) -> &ReportIdentity {
    match table {
        ReportTable::Loaded { identity, .. } | ReportTable::SourceFailed { identity, .. } => {
            identity
        }
    }
}
