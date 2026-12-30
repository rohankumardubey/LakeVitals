use std::path::{Component, Path, PathBuf};

use super::ConfigError;

pub(super) fn resolve(value: &str, base: &Path) -> Result<PathBuf, &'static str> {
    let path = Path::new(value);
    if value.trim().is_empty() || value.chars().any(char::is_control) {
        return Err("Supply a nonblank local path without control characters");
    }
    // Reject URI syntax, including schemes that use a single slash. On Windows,
    // a fully qualified drive path is a native absolute path.
    let uri = value.split_once(':').is_some_and(|(scheme, _)| {
        scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"+.-".contains(&c))
    });
    if (uri && !path.is_absolute())
        || (!path.is_absolute()
            && (path.has_root() || matches!(path.components().next(), Some(Component::Prefix(_)))))
    {
        return Err("Use a native absolute path or a path relative to the configuration file");
    }
    let mut resolved = PathBuf::new();
    for component in base.join(path).components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                resolved.pop();
            }
            _ => resolved.push(component.as_os_str()),
        }
    }
    Ok(resolved)
}

pub(super) fn output_path(
    value: Option<String>,
    base: &Path,
    field: &'static str,
) -> Result<Option<PathBuf>, ConfigError> {
    value
        .map(|value| {
            let separator = value.ends_with(std::path::MAIN_SEPARATOR)
                || (cfg!(windows) && value.ends_with('/'));
            let final_component = value.rsplit(['/', std::path::MAIN_SEPARATOR]).next();
            if separator || matches!(final_component, Some("." | "..")) {
                return Err(ConfigError::field(field, "Specify a report filename"));
            }
            let path = resolve(&value, base).map_err(|reason| ConfigError::field(field, reason))?;
            if path.file_name().is_none() {
                return Err(ConfigError::field(field, "Specify a report filename"));
            }
            Ok(path)
        })
        .transpose()
}
