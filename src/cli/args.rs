use std::{ffi::OsString, path::PathBuf};

pub(super) const HELP: &str = "LakeVitals checks lakehouse table health.

Usage: lakevitals [--help | --version]
       lakevitals scan --config <file> [--format <json|html|both>] [--output <file>] [--overwrite]

Commands:
  scan           Assess configured local Delta tables and write reports

Options:
  -h, --help     Show help
  -V, --version  Show the package version

Run lakevitals scan --help for scan options.";

pub(super) const SCAN_HELP: &str =
    "Usage: lakevitals scan --config <file> [--format <json|html|both>] [--output <file>] [--overwrite]

Options:
  --config <file>  Read explicit table paths and policies from a JSON config
  --format <type>  Write json (default), html or both
  --output <file>  Override the selected format's path relative to the working directory
  --overwrite      Replace existing regular files at the report destinations
  -h, --help       Show scan help

The output directory must already exist. See docs/scan.md for exit codes.";

pub(super) enum Command {
    Help,
    ScanHelp,
    Version,
    Scan(ScanArgs),
}

pub(super) struct ScanArgs {
    pub config: PathBuf,
    pub output: Option<PathBuf>,
    pub formats: &'static [Format],
    pub overwrite: bool,
}

#[derive(Clone, Copy)]
pub(super) enum Format {
    Json,
    Html,
}

impl Format {
    pub fn label(self) -> &'static str {
        match self {
            Self::Json => "JSON",
            Self::Html => "HTML",
        }
    }

    pub fn config_key(self) -> &'static str {
        match self {
            Self::Json => "output.json",
            Self::Html => "output.html",
        }
    }
}

pub(super) fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Command, &'static str> {
    let mut args = args.into_iter();
    let Some(command) = args.next() else {
        return Ok(Command::Help);
    };
    match (command.to_str(), args.next()) {
        (Some("-h" | "--help"), None) => Ok(Command::Help),
        (Some("-V" | "--version"), None) => Ok(Command::Version),
        (Some("scan"), first) => scan(first.into_iter().chain(args)),
        _ => Err("Unknown command or arguments. Run lakevitals --help."),
    }
}

fn scan(args: impl Iterator<Item = OsString>) -> Result<Command, &'static str> {
    let mut config = None;
    let mut output = None;
    let mut formats = None;
    let mut overwrite = false;
    let mut args = args.peekable();
    if matches!(
        args.peek().and_then(|arg| arg.to_str()),
        Some("-h" | "--help")
    ) {
        args.next();
        return if args.next().is_none() {
            Ok(Command::ScanHelp)
        } else {
            Err("Run lakevitals scan --help without other arguments.")
        };
    }
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--config") if config.is_none() => {
                config = Some(path(&mut args, "Supply a path after --config.")?);
            }
            Some("--output") if output.is_none() => {
                output = Some(path(&mut args, "Supply a path after --output.")?);
            }
            Some("--format") if formats.is_none() => {
                let value = args.next();
                let selection: &'static [Format] =
                    match value.as_deref().and_then(|value| value.to_str()) {
                        Some("json") => &[Format::Json],
                        Some("html") => &[Format::Html],
                        Some("both") => &[Format::Json, Format::Html],
                        _ => return Err("Supply json, html, or both after --format."),
                    };
                formats = Some(selection);
            }
            Some("--overwrite") if !overwrite => overwrite = true,
            _ => return Err("Unknown or repeated scan argument. Run lakevitals scan --help."),
        }
    }
    let formats = formats.unwrap_or(&[Format::Json]);
    if formats.len() > 1 && output.is_some() {
        return Err(
            "When using --format both, set output.json and output.html in the configuration.",
        );
    }
    Ok(Command::Scan(ScanArgs {
        config: config.ok_or("Supply --config <file>. Run lakevitals scan --help.")?,
        output,
        formats,
        overwrite,
    }))
}

fn path(
    args: &mut impl Iterator<Item = OsString>,
    message: &'static str,
) -> Result<PathBuf, &'static str> {
    args.next()
        .filter(|value| !value.is_empty() && !value.as_encoded_bytes().starts_with(b"-"))
        .map(PathBuf::from)
        .ok_or(message)
}
