use std::fmt;

use lakevitals::{
    history::{ComparisonError, FindingChange, HistoryError, HistoryStore, RunSide, compare},
    report::ReportRevision,
};

use super::{args::CompareArgs, scan::Status};

pub(super) enum CompareFailure {
    Open(HistoryError),
    Load(RunSide, HistoryError),
    Compare(ComparisonError),
}

impl CompareFailure {
    pub fn exit_code(&self) -> Status {
        match self {
            Self::Open(_)
            | Self::Load(
                _,
                HistoryError::Read(_) | HistoryError::Directory(_) | HistoryError::DirectoryChanged,
            ) => Status::ExecutionFailure,
            Self::Load(_, _) | Self::Compare(_) => Status::InvalidInput,
        }
    }
}

impl fmt::Display for CompareFailure {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open(error) => write!(out, "{error}"),
            Self::Load(side, error) => write!(out, "{side}. {error}"),
            Self::Compare(error) => write!(out, "{error}"),
        }
    }
}

pub(super) fn execute(args: &CompareArgs) -> Result<Status, CompareFailure> {
    let store = HistoryStore::open(&args.directory).map_err(CompareFailure::Open)?;
    let before = store
        .load(&args.baseline)
        .map_err(|error| CompareFailure::Load(RunSide::Baseline, error))?;
    let after = store
        .load(&args.current)
        .map_err(|error| CompareFailure::Load(RunSide::Current, error))?;
    let result = compare(&before.report, &after.report).map_err(CompareFailure::Compare)?;
    println!(
        "Baseline {} ({} ms UTC), current {} ({} ms UTC).",
        before.id.as_str(),
        result.baseline_at_utc_ms,
        after.id.as_str(),
        result.current_at_utc_ms
    );
    for table in &result.tables {
        println!(
            "{} / {} ({:?})",
            table.identity.source_id,
            table.identity.table_id.as_deref().expect("scope validated"),
            table.identity.format,
        );
        match &table.checks {
            Ok(checks) => {
                println!(
                    "  Revision {} -> {}",
                    revision_text(table.baseline_revision),
                    revision_text(table.current_revision)
                );
                for check in checks {
                    match &check.changes {
                        Ok(changes) if changes.is_empty() => {
                            println!("  {}: No findings in either run.", check.rule_id)
                        }
                        Ok(changes) => {
                            for change in changes {
                                print_change(check.rule_id, change);
                            }
                        }
                        Err(reason) => println!("  {}: Not comparable. {reason}", check.rule_id),
                    }
                }
            }
            Err(reason) => println!("  Not comparable. {reason}"),
        }
    }
    Ok(if result.is_complete() {
        Status::Complete
    } else {
        Status::Incomplete
    })
}

fn revision_text(revision: Option<&ReportRevision>) -> &str {
    revision
        .and_then(|revision| revision.revision.as_deref())
        .unwrap_or("withheld")
}

fn print_change(rule: &str, change: &FindingChange<'_>) {
    print!("  {rule}: {:?}. {}", change.status, change.kind);
    match (change.baseline, change.current) {
        (Some(before), Some(after)) => {
            println!(" ({}: {} -> {})", after.metric, before.value, after.value)
        }
        (Some(before), None) => println!(" (baseline {}: {})", before.metric, before.value),
        (None, Some(after)) => println!(" (current {}: {})", after.metric, after.value),
        (None, None) => println!(),
    }
}
