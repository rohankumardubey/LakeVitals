use std::{
    collections::HashSet,
    fmt, fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use lakevitals::config::{TableInput, TableSource};

#[cfg(all(test, unix))]
#[path = "destination_tests.rs"]
mod tests;

#[derive(Debug)]
pub(super) enum DestinationError {
    Unsafe(&'static str),
    Exists,
    Io(&'static str, io::ErrorKind),
}

impl fmt::Display for DestinationError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsafe(message) => out.write_str(message),
            Self::Exists => out
                .write_str("A report destination exists. Choose another file or use --overwrite."),
            Self::Io(action, kind) => write!(out, "Could not {action} ({kind})."),
        }
    }
}

/// Validate before loading tables and recheck the resolved path before staging
/// and publishing. The destination directory must already exist.
pub(super) struct Destination<'a> {
    requested: PathBuf,
    resolved: PathBuf,
    config: &'a Path,
    tables: &'a [TableInput],
    overwrite: bool,
}

impl<'a> Destination<'a> {
    pub fn prepare(
        path: &Path,
        config: &'a Path,
        tables: &'a [TableInput],
        overwrite: bool,
    ) -> Result<Self, DestinationError> {
        let filename = path
            .as_os_str()
            .as_encoded_bytes()
            .rsplit(|&byte| byte == b'/' || (cfg!(windows) && byte == b'\\'))
            .next();
        if matches!(filename, None | Some(b"" | b"." | b"..")) || path.file_name().is_none() {
            return Err(DestinationError::Unsafe("Specify a report filename."));
        }
        let requested = std::path::absolute(path)
            .map_err(|error| io_error("resolve the report path", &error))?;
        let resolved = resolve(&requested, config, tables, overwrite)?;
        Ok(Self {
            requested,
            resolved,
            config,
            tables,
            overwrite,
        })
    }

    pub fn aliases(&self, other: &Self) -> bool {
        self.resolved
            .as_os_str()
            .as_encoded_bytes()
            .eq_ignore_ascii_case(other.resolved.as_os_str().as_encoded_bytes())
            || same_existing_file(&self.resolved, &other.resolved)
    }

    pub fn stage(&self, contents: &str) -> Result<StagedReport<'_, 'a>, DestinationError> {
        self.recheck()?;
        let parent = self
            .resolved
            .parent()
            .expect("validated destination has a parent");
        let mut staged = tempfile::Builder::new()
            .prefix(".lakevitals-")
            .tempfile_in(parent)
            .map_err(|error| io_error("stage the report in the output directory", &error))?;
        staged
            .as_file_mut()
            .write_all(contents.as_bytes())
            .and_then(|()| staged.as_file().sync_all())
            .map_err(|error| io_error("write the staged report", &error))?;
        Ok(StagedReport {
            destination: self,
            file: staged,
        })
    }

    fn recheck(&self) -> Result<(), DestinationError> {
        let resolved = resolve(&self.requested, self.config, self.tables, self.overwrite)?;
        if resolved != self.resolved {
            return Err(DestinationError::Unsafe(
                "The report destination changed during the scan.",
            ));
        }
        Ok(())
    }
}

#[cfg(unix)]
fn same_existing_file(left: &Path, right: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;

    match (fs::metadata(left), fs::metadata(right)) {
        (Ok(left), Ok(right)) => (left.dev(), left.ino()) == (right.dev(), right.ino()),
        _ => false,
    }
}

#[cfg(not(unix))]
fn same_existing_file(left: &Path, right: &Path) -> bool {
    match (fs::canonicalize(left), fs::canonicalize(right)) {
        (Ok(left), Ok(right)) => left == right,
        _ => false,
    }
}

pub(super) struct StagedReport<'plan, 'config> {
    destination: &'plan Destination<'config>,
    file: tempfile::NamedTempFile,
}

impl StagedReport<'_, '_> {
    pub fn publish(self) -> Result<(), DestinationError> {
        let destination = self.destination;
        destination.recheck()?;
        let result = if destination.overwrite {
            self.file.persist(&destination.resolved)
        } else {
            self.file.persist_noclobber(&destination.resolved)
        };
        result.map(|_| ()).map_err(|error| {
            if !destination.overwrite && error.error.kind() == io::ErrorKind::AlreadyExists {
                DestinationError::Exists
            } else {
                io_error("publish the report", &error.error)
            }
        })
    }
}

fn resolve(
    requested: &Path,
    config: &Path,
    tables: &[TableInput],
    overwrite: bool,
) -> Result<PathBuf, DestinationError> {
    let parent = requested
        .parent()
        .expect("validated destination has a parent");
    let resolved_parent = fs::canonicalize(parent).map_err(|error| {
        io_error(
            "resolve the report directory. Create it before scanning",
            &error,
        )
    })?;
    if !fs::metadata(&resolved_parent)
        .map_err(|error| io_error("inspect the report directory", &error))?
        .is_dir()
    {
        return Err(DestinationError::Io(
            "use the report parent as a directory",
            io::ErrorKind::NotADirectory,
        ));
    }
    let resolved = resolved_parent.join(requested.file_name().expect("validated report filename"));
    let config_file = fs::canonicalize(config)
        .map_err(|error| io_error("resolve the configuration file", &error))?;
    if resolved == config_file {
        return Err(DestinationError::Unsafe(
            "The report destination overlaps the configuration file.",
        ));
    }

    protect_sources(requested, &resolved, tables)?;
    protect_delta_directories(parent, &resolved_parent)?;

    match fs::symlink_metadata(&resolved) {
        Ok(info) if info.is_file() && overwrite => {}
        Ok(info) if info.is_file() => return Err(DestinationError::Exists),
        Ok(_) => {
            return Err(DestinationError::Unsafe(
                "The report destination must be a regular file, without a symbolic link.",
            ));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(io_error("inspect the report destination", &error)),
    }
    Ok(resolved)
}

fn protect_sources(
    requested: &Path,
    resolved: &Path,
    tables: &[TableInput],
) -> Result<(), DestinationError> {
    let mut resolved_sources = HashSet::new();
    for table in tables {
        let TableSource::LocalDelta { path } = table.source();
        reject_overlap(requested, resolved, path)?;
        // A missing or unreadable source belongs in the report as a load
        // failure. Its configured path is still protected above.
        if let Ok(source) = fs::canonicalize(path) {
            reject_overlap(requested, resolved, &source)?;
            if let Ok(log) = fs::canonicalize(source.join("_delta_log")) {
                reject_overlap(requested, resolved, &log)?;
            }
            if !resolved_sources.insert(source) {
                return Err(DestinationError::Unsafe(
                    "Two configured tables resolve to the same local source.",
                ));
            }
        }
    }
    Ok(())
}

fn reject_overlap(
    requested: &Path,
    resolved: &Path,
    source: &Path,
) -> Result<(), DestinationError> {
    if [requested, resolved]
        .into_iter()
        .any(|output| output.starts_with(source) || source.starts_with(output))
    {
        return Err(DestinationError::Unsafe(
            "Choose a report destination outside source table and log directories.",
        ));
    }
    Ok(())
}

fn protect_delta_directories(
    parent: &Path,
    resolved_parent: &Path,
) -> Result<(), DestinationError> {
    let overlap = DestinationError::Unsafe(
        "Choose a report destination outside Delta table and log directories.",
    );
    for directory in [parent, resolved_parent]
        .into_iter()
        .flat_map(Path::ancestors)
    {
        if directory
            .file_name()
            .is_some_and(|name| name == "_delta_log")
        {
            return Err(overlap);
        }
        match fs::symlink_metadata(directory.join("_delta_log")) {
            Ok(_) => return Err(overlap),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(io_error(
                    "check the report directory for Delta metadata",
                    &error,
                ));
            }
        }
    }
    Ok(())
}

fn io_error(action: &'static str, error: &io::Error) -> DestinationError {
    DestinationError::Io(action, error.kind())
}
