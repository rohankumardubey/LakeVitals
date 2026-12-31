use std::{
    fmt,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use lakevitals::{
    config::{ConfigError, ScanConfig, TableSource},
    diagnostics::{DiagnosticRun, DiagnosticRunner},
    model::{
        NormalizedSnapshot, ScanError, ScanErrorKind, TableAssessment, TableFormat, TableIdentity,
        UnixMillis,
    },
    report::{JsonReport, ReportError, ReportTarget},
    sources::delta::LocalDeltaReader,
    summary::AssessmentSummary,
};

use super::{
    args::{Format, ScanArgs},
    destination::{Destination, DestinationError},
};

#[cfg(test)]
#[path = "scan_tests.rs"]
mod tests;

#[derive(Clone, Copy)]
#[repr(u8)]
pub(super) enum Status {
    Complete = 0,
    Findings = 1,
    InvalidInput = 2,
    Incomplete = 3,
    ExecutionFailure = 4,
}

pub(super) enum ScanFailure {
    Config(ConfigError),
    MissingOutput(Format),
    Destination(DestinationError),
    Clock,
    Report(ReportError),
}

impl ScanFailure {
    pub fn exit_code(&self) -> Status {
        match self {
            Self::Config(_)
            | Self::MissingOutput(_)
            | Self::Destination(DestinationError::Unsafe(_)) => Status::InvalidInput,
            Self::Clock | Self::Report(_) | Self::Destination(_) => Status::ExecutionFailure,
        }
    }
}

impl fmt::Display for ScanFailure {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Config(error) => write!(out, "{error}"),
            Self::MissingOutput(format) => {
                write!(
                    out,
                    "Set {} in the configuration or supply --output <file> for a single format.",
                    format.config_key()
                )
            }
            Self::Destination(error) => write!(out, "{error}"),
            Self::Clock => {
                out.write_str("The system clock cannot provide a supported assessment timestamp.")
            }
            Self::Report(error) => write!(out, "{error}"),
        }
    }
}

pub(super) fn execute(args: &ScanArgs) -> Result<Status, ScanFailure> {
    let config = ScanConfig::load(&args.config).map_err(ScanFailure::Config)?;
    let destinations = args
        .formats
        .iter()
        .map(|&format| {
            let configured = match format {
                Format::Json => config.output().json_path(),
                Format::Html => config.output().html_path(),
            };
            let output = args
                .output
                .as_deref()
                .or(configured)
                .ok_or(ScanFailure::MissingOutput(format))?;
            let destination =
                Destination::prepare(output, &args.config, config.tables(), args.overwrite)
                    .map_err(ScanFailure::Destination)?;
            Ok((format, destination))
        })
        .collect::<Result<Vec<_>, ScanFailure>>()?;
    validate_distinct(&destinations)?;
    let assessed_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| i64::try_from(duration.as_millis()).ok())
        .map(UnixMillis)
        .ok_or(ScanFailure::Clock)?;

    let reader = LocalDeltaReader::new();
    let run = assess(&config, assessed_at, |path, time| {
        reader.read_snapshot(path, time)
    });
    let summary = AssessmentSummary::from_run(&run);
    let targets = vec![ReportTarget::new("local-delta"); run.tables.len()];
    let report = JsonReport::from_summary(&summary, &targets).map_err(ScanFailure::Report)?;
    let staged = destinations
        .iter()
        .map(|(format, destination)| {
            let contents = match format {
                Format::Json => report.to_json().map_err(ScanFailure::Report)?,
                Format::Html => report.to_html(),
            };
            destination
                .stage(&contents)
                .map_err(ScanFailure::Destination)
        })
        .collect::<Result<Vec<_>, _>>()?;
    for (file, format) in staged.into_iter().zip(args.formats) {
        validate_distinct(&destinations)?;
        file.publish().map_err(ScanFailure::Destination)?;
        println!("{} report written.", format.label());
    }
    Ok(print_result(&summary))
}

fn validate_distinct(destinations: &[(Format, Destination<'_>)]) -> Result<(), ScanFailure> {
    if let [(_, first), (_, second)] = destinations
        && first.aliases(second)
    {
        return Err(ScanFailure::Destination(DestinationError::Unsafe(
            "JSON and HTML must resolve to distinct report destinations.",
        )));
    }
    Ok(())
}

fn assess(
    config: &ScanConfig,
    assessed_at: UnixMillis,
    mut load: impl FnMut(&Path, UnixMillis) -> Result<NormalizedSnapshot, ScanError>,
) -> DiagnosticRun {
    let runner = DiagnosticRunner::new(config.rules(), assessed_at);
    let tables = config
        .tables()
        .iter()
        .map(|table| {
            let TableSource::LocalDelta { path } = table.source();
            match load(path, assessed_at) {
                Ok(snapshot) => runner.evaluate_snapshot(&snapshot),
                Err(error) => runner.source_failed(
                    TableIdentity {
                        id: table.id().to_owned(),
                        format: TableFormat::Delta,
                        location: None,
                    },
                    error,
                ),
            }
        })
        .collect();
    DiagnosticRun::new(assessed_at, tables)
}

fn print_result(summary: &AssessmentSummary<'_>) -> Status {
    for (index, table) in summary.run().tables.iter().enumerate() {
        if let TableAssessment::Failed { error, .. } = table {
            let reason = match error.kind {
                ScanErrorKind::AccessDenied => "access denied",
                ScanErrorKind::NotFound => "source not found",
                ScanErrorKind::InvalidTable => "invalid or incomplete Delta metadata",
                ScanErrorKind::UnsupportedFeature => "unsupported Delta feature",
                ScanErrorKind::Io => "metadata read failed",
            };
            eprintln!("Table {}: {reason}.", index + 1);
        }
    }

    let tables = summary.table_counts();
    let checks = summary.check_counts();
    let findings = summary.prioritized_findings().len();
    println!(
        "Tables loaded: {}/{}. Checks completed: {}/{}. Findings: {findings}.",
        tables.loaded,
        tables.requested(),
        checks.completed(),
        checks.selected(),
    );
    if tables.failed > 0 || checks.completed() < checks.selected() {
        eprintln!(
            "Assessment incomplete. Partial: {}. Not assessed: {}. Errors: {}. Skipped after source failures: {}.",
            checks.partial, checks.not_assessed, checks.errors, checks.skipped_source_failure,
        );
        Status::Incomplete
    } else if findings > 0 {
        Status::Findings
    } else {
        Status::Complete
    }
}
