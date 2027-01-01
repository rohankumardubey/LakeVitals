use std::{
    fmt, fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

use crate::{
    publication::{Destination, DestinationError, StagedFile},
    report::{JsonReport, ReportError},
};

use super::{ScopeError, scope};

pub const HISTORY_VERSION: u32 = 1;

/// A run name, unique within a store and safe on case-insensitive filesystems.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunId(String);

impl RunId {
    pub fn new(value: &str) -> Result<Self, HistoryError> {
        let bytes = value.as_bytes();
        let alphanumeric = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit();
        if bytes.len() > 64
            || !bytes.first().copied().is_some_and(alphanumeric)
            || !bytes
                .iter()
                .copied()
                .all(|byte| alphanumeric(byte) || matches!(byte, b'-' | b'_'))
        {
            return Err(HistoryError::InvalidRunId);
        }
        Ok(Self(value.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    fn filename(&self) -> String {
        format!("run-{}.json", self.as_str())
    }
}

#[derive(Debug)]
pub enum HistoryError {
    InvalidRunId,
    Directory(io::ErrorKind),
    DirectoryChanged,
    MissingRun,
    DuplicateRun,
    Read(io::ErrorKind),
    CorruptRun,
    UnsupportedVersion(u32),
    RunIdMismatch,
    InvalidScope(ScopeError),
    Destination(DestinationError),
    Report(ReportError),
    Encode,
}

impl fmt::Display for HistoryError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRunId => out.write_str("Use a run ID of up to 64 lowercase ASCII letters, digits, hyphens or underscores, starting with a letter or digit."),
            Self::Directory(kind) => write!(out, "Could not open the history directory ({kind})."),
            Self::DirectoryChanged => out.write_str("The history directory changed during the operation."),
            Self::MissingRun => out.write_str("The requested history run does not exist."),
            Self::DuplicateRun => out.write_str("The history run already exists. Choose a new run ID."),
            Self::Read(kind) => write!(out, "Could not read the history run ({kind})."),
            Self::CorruptRun => out.write_str("The history entry is not a valid run document."),
            Self::UnsupportedVersion(version) => write!(out, "Unsupported history version {version}."),
            Self::RunIdMismatch => out.write_str("The saved run ID does not match the requested run."),
            Self::InvalidScope(error) => write!(out, "{error}"),
            Self::Destination(error) => write!(out, "{error}"),
            Self::Report(error) => write!(out, "{error}"),
            Self::Encode => out.write_str("Could not encode the history entry."),
        }
    }
}

impl std::error::Error for HistoryError {}

impl From<DestinationError> for HistoryError {
    fn from(error: DestinationError) -> Self {
        match error {
            DestinationError::Exists => Self::DuplicateRun,
            error => Self::Destination(error),
        }
    }
}

/// A versioned, immutable entry loaded from a local store.
#[derive(Debug)]
pub struct SavedRun {
    pub id: RunId,
    pub report: JsonReport,
}

/// A caller-owned directory of versioned JSON run entries.
pub struct HistoryStore {
    requested: PathBuf,
    resolved: PathBuf,
}

impl HistoryStore {
    /// Open an existing directory. Writes independently check source boundaries.
    pub fn open(directory: &Path) -> Result<Self, HistoryError> {
        let requested = std::path::absolute(directory).map_err(directory_error)?;
        let resolved = resolve(&requested)?;
        Ok(Self {
            requested,
            resolved,
        })
    }

    pub fn directory(&self) -> &Path {
        &self.resolved
    }

    /// Preflight an immutable run destination. Supply all selected local source
    /// roots, including paths whose snapshots could not be loaded.
    pub fn prepare<'a>(
        &self,
        id: RunId,
        sources: &'a [&'a Path],
    ) -> Result<PreparedRun<'a>, HistoryError> {
        self.recheck()?;
        let target = self.requested.join(id.filename());
        let destination = Destination::prepare(&target, None, sources, false)?;
        if destination.resolved_path().parent() != Some(self.directory()) {
            return Err(HistoryError::DirectoryChanged);
        }
        Ok(PreparedRun { id, destination })
    }

    /// Load exactly the named run. In-progress temporary files are invisible.
    pub fn load(&self, id: &RunId) -> Result<SavedRun, HistoryError> {
        self.recheck()?;
        let path = self.resolved.join(id.filename());
        let metadata = fs::symlink_metadata(&path).map_err(read_error)?;
        if !metadata.is_file() {
            return Err(HistoryError::CorruptRun);
        }
        let text = fs::read_to_string(path).map_err(read_error)?;
        if !text.trim_start().starts_with('{') {
            return Err(HistoryError::CorruptRun);
        }
        let entry: Entry<'_> = serde_json::from_str(&text).map_err(|_| HistoryError::CorruptRun)?;
        if entry.history_version != HISTORY_VERSION {
            return Err(HistoryError::UnsupportedVersion(entry.history_version));
        }
        if entry.run_id != id.as_str() {
            return Err(HistoryError::RunIdMismatch);
        }
        let report = JsonReport::from_json(entry.report.get()).map_err(HistoryError::Report)?;
        validate_report(&report)?;
        Ok(SavedRun {
            id: id.clone(),
            report,
        })
    }

    fn recheck(&self) -> Result<(), HistoryError> {
        if resolve(&self.requested)? == self.resolved {
            Ok(())
        } else {
            Err(HistoryError::DirectoryChanged)
        }
    }
}

pub struct PreparedRun<'a> {
    id: RunId,
    destination: Destination<'a>,
}

impl<'a> PreparedRun<'a> {
    /// Write and sync the entry in the history directory before publication.
    pub fn stage(&self, report: &JsonReport) -> Result<StagedRun<'_, 'a>, HistoryError> {
        validate_report(report)?;
        let report = report.to_json().map_err(HistoryError::Report)?;
        let report = RawValue::from_string(report).map_err(|_| HistoryError::Encode)?;
        let entry = Entry {
            history_version: HISTORY_VERSION,
            run_id: self.id.as_str(),
            report: &report,
        };
        let mut contents =
            serde_json::to_string_pretty(&entry).map_err(|_| HistoryError::Encode)?;
        contents.push('\n');
        Ok(StagedRun {
            file: self.destination.stage(&contents)?,
        })
    }
}

/// A run that is invisible until published. Dropping it abandons the write.
pub struct StagedRun<'plan, 'sources> {
    file: StagedFile<'plan, 'sources>,
}

impl StagedRun<'_, '_> {
    pub fn publish(self) -> Result<(), HistoryError> {
        self.file.publish().map_err(Into::into)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry<'a> {
    history_version: u32,
    run_id: &'a str,
    #[serde(borrow)]
    report: &'a RawValue,
}

fn resolve(directory: &Path) -> Result<PathBuf, HistoryError> {
    let path = fs::canonicalize(directory).map_err(directory_error)?;
    if fs::metadata(&path).map_err(directory_error)?.is_dir() {
        Ok(path)
    } else {
        Err(HistoryError::Directory(io::ErrorKind::NotADirectory))
    }
}

fn directory_error(error: io::Error) -> HistoryError {
    HistoryError::Directory(error.kind())
}

fn read_error(error: io::Error) -> HistoryError {
    match error.kind() {
        io::ErrorKind::NotFound => HistoryError::MissingRun,
        io::ErrorKind::InvalidData => HistoryError::CorruptRun,
        kind => HistoryError::Read(kind),
    }
}

fn validate_report(report: &JsonReport) -> Result<(), HistoryError> {
    scope::index(report).map_err(HistoryError::InvalidScope)?;
    if report.summary().matches_coverage(report.tables()) {
        Ok(())
    } else {
        Err(HistoryError::CorruptRun)
    }
}
