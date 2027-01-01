use std::{ffi::OsString, path::PathBuf};

use lakevitals::history::RunId;

pub(super) const HELP: &str = "LakeVitals checks lakehouse table health.

Usage: lakevitals [--help | --version]
       lakevitals scan --config <file> [--format <json|html|both>] [--output <file>] [--overwrite]
       lakevitals compare --history-dir <dir> --baseline <run-id> --current <run-id>

Commands:
  scan           Assess configured local Delta tables and write reports
  compare        Compare two saved local assessments

Options:
  -h, --help     Show help
  -V, --version  Show the package version

Run lakevitals scan --help or lakevitals compare --help for command options.";

pub(super) const SCAN_HELP: &str =
    "Usage: lakevitals scan --config <file> [--format <json|html|both>] [--output <file>] [--overwrite]
                     [--history-dir <dir> --run-id <run-id> --source-id <source-id>]

Options:
  --config <file>  Read explicit table paths and policies from a JSON config
  --format <type>  Write json (default), html or both
  --output <file>  Override the selected format's path relative to the working directory
  --overwrite      Replace existing regular files at the report destinations
  --history-dir <dir>  Save a run in an existing local history directory
  --run-id <id>        Name the immutable history entry
  --source-id <id>     Identify the source scope with a stable public alias
  -h, --help       Show scan help

The output directory must already exist. See docs/scan.md for exit codes.";

pub(super) const COMPARE_HELP: &str =
    "Usage: lakevitals compare --history-dir <dir> --baseline <run-id> --current <run-id>

Compare two explicit saved runs in the same history directory.
See docs/history.md for compatibility rules and comparison exit codes.";

pub(super) enum Command {
    Help,
    ScanHelp,
    CompareHelp,
    Version,
    Scan(ScanArgs),
    Compare(CompareArgs),
}

pub(super) struct ScanArgs {
    pub config: PathBuf,
    pub output: Option<PathBuf>,
    pub formats: &'static [Format],
    pub overwrite: bool,
    pub history: Option<ScanHistory>,
}

pub(super) struct ScanHistory {
    pub directory: PathBuf,
    pub run_id: RunId,
    pub source_id: String,
}

pub(super) struct CompareArgs {
    pub directory: PathBuf,
    pub baseline: RunId,
    pub current: RunId,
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
        (Some("compare"), first) => compare(first.into_iter().chain(args)),
        _ => Err("Unknown command or arguments. Run lakevitals --help."),
    }
}

fn scan(args: impl Iterator<Item = OsString>) -> Result<Command, &'static str> {
    let mut config = None;
    let mut output = None;
    let mut formats = None;
    let mut overwrite = false;
    let mut history_directory = None;
    let mut history_id = None;
    let mut source_id = None;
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
            Some("--history-dir") if history_directory.is_none() => {
                history_directory = Some(path(&mut args, "Supply a path after --history-dir.")?);
            }
            Some("--run-id") if history_id.is_none() => {
                history_id = Some(run_id(&mut args)?);
            }
            Some("--source-id") if source_id.is_none() => {
                source_id = Some(text(
                    &mut args,
                    "Supply a public source ID after --source-id.",
                )?);
            }
            _ => return Err("Unknown or repeated scan argument. Run lakevitals scan --help."),
        }
    }
    let formats = formats.unwrap_or(&[Format::Json]);
    if formats.len() > 1 && output.is_some() {
        return Err(
            "When using --format both, set output.json and output.html in the configuration.",
        );
    }
    let history = match (history_directory, history_id, source_id) {
        (None, None, None) => None,
        (Some(directory), Some(run_id), Some(source_id)) => Some(ScanHistory {
            directory,
            run_id,
            source_id,
        }),
        _ => return Err("Supply --history-dir, --run-id and --source-id together."),
    };
    Ok(Command::Scan(ScanArgs {
        config: config.ok_or("Supply --config <file>. Run lakevitals scan --help.")?,
        output,
        formats,
        overwrite,
        history,
    }))
}

fn compare(args: impl Iterator<Item = OsString>) -> Result<Command, &'static str> {
    let mut directory = None;
    let mut baseline = None;
    let mut current = None;
    let mut args = args.peekable();
    if matches!(
        args.peek().and_then(|arg| arg.to_str()),
        Some("-h" | "--help")
    ) {
        args.next();
        return if args.next().is_none() {
            Ok(Command::CompareHelp)
        } else {
            Err("Run lakevitals compare --help without other arguments.")
        };
    }
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--history-dir") if directory.is_none() => {
                directory = Some(path(&mut args, "Supply a path after --history-dir.")?);
            }
            Some("--baseline") if baseline.is_none() => baseline = Some(run_id(&mut args)?),
            Some("--current") if current.is_none() => current = Some(run_id(&mut args)?),
            _ => {
                return Err("Unknown or repeated compare argument. Run lakevitals compare --help.");
            }
        }
    }
    match (directory, baseline, current) {
        (Some(directory), Some(baseline), Some(current)) => Ok(Command::Compare(CompareArgs {
            directory,
            baseline,
            current,
        })),
        _ => Err("Supply --history-dir, --baseline and --current. Run lakevitals compare --help."),
    }
}

fn run_id(args: &mut impl Iterator<Item = OsString>) -> Result<RunId, &'static str> {
    let message = "Use a run ID of up to 64 lowercase ASCII letters, digits, hyphens or underscores, starting with a letter or digit.";
    RunId::new(&text(args, message)?).map_err(|_| message)
}

fn text(
    args: &mut impl Iterator<Item = OsString>,
    message: &'static str,
) -> Result<String, &'static str> {
    args.next()
        .and_then(|value| value.into_string().ok())
        .filter(|value| !value.is_empty() && !value.starts_with('-'))
        .ok_or(message)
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
