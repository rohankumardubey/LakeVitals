use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

use crate::{
    disclosure::is_public_label,
    report::{
        JsonReport, ReportCheck, ReportFormat, ReportIdentity, ReportOutcome, ReportRevision,
        ReportTable, SourceErrorCode, public_policy_revision, public_version,
    },
};

use super::{
    FindingChange, ScopeError,
    finding::{self, Rule},
    scope,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunSide {
    Baseline,
    Current,
}

impl fmt::Display for RunSide {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::Baseline => "Baseline",
            Self::Current => "Current run",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComparisonError {
    ReportVersion,
    ModelVersion,
    Scope(RunSide, ScopeError),
    ScopeMismatch,
    InvalidCoverage(RunSide),
    TimeOrder,
}

impl fmt::Display for ComparisonError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ReportVersion => out.write_str("The runs use different report schema versions."),
            Self::ModelVersion => {
                out.write_str("The runs use different assessment model versions.")
            }
            Self::Scope(side, error) => {
                write!(out, "{side} has an invalid comparison scope. {error}")
            }
            Self::ScopeMismatch => {
                out.write_str("The runs select different source IDs, table aliases or formats.")
            }
            Self::InvalidCoverage(side) => write!(out, "{side} has inconsistent coverage totals."),
            Self::TimeOrder => out.write_str("The current assessment predates the baseline."),
        }
    }
}

impl std::error::Error for ComparisonError {}

/// A table or check whose evidence cannot support a comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComparisonLimit {
    UnknownFormat,
    SourceFailed(RunSide, SourceErrorCode),
    MissingSnapshotIdentity(RunSide),
    AdapterMismatch,
    InvalidRuleIdentity(RunSide),
    NoSelectedChecks,
    CheckNotSelected(RunSide),
    RuleVersionMissing(RunSide),
    RuleVersionMismatch,
    PolicyMissing(RunSide),
    PolicyMismatch,
    IncompleteCheck(RunSide, ReportOutcome),
    FindingSemantics,
}

impl fmt::Display for ComparisonLimit {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownFormat => out.write_str("The table format is unspecified."),
            Self::SourceFailed(side, code) => {
                write!(out, "{side} failed to load the table. {}", code.message())
            }
            Self::MissingSnapshotIdentity(side) => {
                write!(out, "{side} lacks a source revision or adapter identity.")
            }
            Self::AdapterMismatch => {
                out.write_str("The snapshot adapters or adapter versions differ.")
            }
            Self::InvalidRuleIdentity(side) => {
                write!(out, "{side} has missing or repeated rule identities.")
            }
            Self::NoSelectedChecks => {
                out.write_str("Neither run selected any checks for this table.")
            }
            Self::CheckNotSelected(side) => write!(out, "{side} did not select this check."),
            Self::RuleVersionMissing(side) => write!(out, "{side} lacks a public rule version."),
            Self::RuleVersionMismatch => out.write_str("The rule versions differ."),
            Self::PolicyMissing(side) => write!(out, "{side} lacks a recognized effective policy."),
            Self::PolicyMismatch => out.write_str("The effective policies differ."),
            Self::IncompleteCheck(side, outcome) => {
                let status = match outcome {
                    ReportOutcome::Partial { .. } => "partial",
                    ReportOutcome::NotAssessed { .. } => "not assessed",
                    ReportOutcome::Error { .. } => "failed",
                    ReportOutcome::Passed | ReportOutcome::Findings => "inconsistent",
                };
                write!(out, "{side} check was {status}.")
            }
            Self::FindingSemantics => {
                out.write_str("The finding semantics or decision evidence could not be matched.")
            }
        }
    }
}

#[derive(Debug)]
pub struct Comparison<'a> {
    pub baseline_at_utc_ms: i64,
    pub current_at_utc_ms: i64,
    pub tables: Vec<TableComparison<'a>>,
}

impl Comparison<'_> {
    pub fn is_complete(&self) -> bool {
        self.tables.iter().all(|table| {
            table
                .checks
                .as_ref()
                .is_ok_and(|checks| checks.iter().all(|check| check.changes.is_ok()))
        })
    }
}

#[derive(Debug)]
pub struct TableComparison<'a> {
    pub identity: &'a ReportIdentity,
    pub baseline_revision: Option<&'a ReportRevision>,
    pub current_revision: Option<&'a ReportRevision>,
    pub checks: Result<Vec<CheckComparison<'a>>, ComparisonLimit>,
}

#[derive(Debug)]
pub struct CheckComparison<'a> {
    pub rule_id: &'a str,
    pub changes: Result<Vec<FindingChange<'a>>, ComparisonLimit>,
}

/// Compare compatible run scopes. A partial result can contain useful changes
/// for completed checks while identifying checks that could not be compared.
pub fn compare<'a>(
    baseline: &'a JsonReport,
    current: &'a JsonReport,
) -> Result<Comparison<'a>, ComparisonError> {
    if baseline.schema_version() != current.schema_version() {
        return Err(ComparisonError::ReportVersion);
    }
    if baseline.model_version() != current.model_version() {
        return Err(ComparisonError::ModelVersion);
    }
    let baseline_at_utc_ms = baseline.assessed_at_utc_ms();
    let current_at_utc_ms = current.assessed_at_utc_ms();
    if current_at_utc_ms < baseline_at_utc_ms {
        return Err(ComparisonError::TimeOrder);
    }
    for (report, side) in [(baseline, RunSide::Baseline), (current, RunSide::Current)] {
        if !report.summary().matches_coverage(report.tables()) {
            return Err(ComparisonError::InvalidCoverage(side));
        }
    }
    let baseline =
        scope::index(baseline).map_err(|error| ComparisonError::Scope(RunSide::Baseline, error))?;
    let current =
        scope::index(current).map_err(|error| ComparisonError::Scope(RunSide::Current, error))?;
    if baseline.keys().ne(current.keys()) {
        return Err(ComparisonError::ScopeMismatch);
    }

    let tables = baseline
        .into_values()
        .zip(current.into_values())
        .map(|(before, after)| TableComparison {
            identity: scope::identity(after),
            baseline_revision: revision(before),
            current_revision: revision(after),
            checks: compare_table(before, after),
        })
        .collect();
    Ok(Comparison {
        baseline_at_utc_ms,
        current_at_utc_ms,
        tables,
    })
}

fn revision(table: &ReportTable) -> Option<&ReportRevision> {
    match table {
        ReportTable::Loaded { snapshot, .. } => Some(snapshot),
        ReportTable::SourceFailed { .. } => None,
    }
}

fn compare_table<'a>(
    baseline: &'a ReportTable,
    current: &'a ReportTable,
) -> Result<Vec<CheckComparison<'a>>, ComparisonLimit> {
    if scope::identity(current).format == ReportFormat::Other {
        return Err(ComparisonLimit::UnknownFormat);
    }
    let (baseline_snapshot, baseline_checks) = loaded(baseline, RunSide::Baseline)?;
    let (current_snapshot, current_checks) = loaded(current, RunSide::Current)?;
    if baseline_snapshot.adapter_name != current_snapshot.adapter_name
        || baseline_snapshot.adapter_version != current_snapshot.adapter_version
    {
        return Err(ComparisonLimit::AdapterMismatch);
    }
    let baseline_checks = index_checks(baseline_checks, RunSide::Baseline)?;
    let current_checks = index_checks(current_checks, RunSide::Current)?;
    let rule_ids: BTreeSet<_> = baseline_checks
        .keys()
        .chain(current_checks.keys())
        .copied()
        .collect();
    if rule_ids.is_empty() {
        return Err(ComparisonLimit::NoSelectedChecks);
    }
    Ok(rule_ids
        .into_iter()
        .map(|rule_id| CheckComparison {
            rule_id,
            changes: compare_check(
                rule_id,
                baseline_checks.get(rule_id).copied(),
                current_checks.get(rule_id).copied(),
            ),
        })
        .collect())
}

fn loaded(
    table: &ReportTable,
    side: RunSide,
) -> Result<(&ReportRevision, &[ReportCheck]), ComparisonLimit> {
    match table {
        ReportTable::Loaded {
            snapshot, checks, ..
        } if snapshot.revision.as_deref().is_some_and(is_public_label)
            && snapshot
                .adapter_name
                .as_deref()
                .is_some_and(is_public_label)
            && snapshot
                .adapter_version
                .as_deref()
                .and_then(public_version)
                .is_some() =>
        {
            Ok((snapshot, checks))
        }
        ReportTable::Loaded { .. } => Err(ComparisonLimit::MissingSnapshotIdentity(side)),
        ReportTable::SourceFailed { error, .. } => Err(ComparisonLimit::SourceFailed(side, *error)),
    }
}

fn index_checks(
    checks: &[ReportCheck],
    side: RunSide,
) -> Result<BTreeMap<&str, &ReportCheck>, ComparisonLimit> {
    let mut indexed = BTreeMap::new();
    for check in checks {
        let id = check
            .context
            .rule_id
            .as_deref()
            .filter(|id| is_public_label(id))
            .ok_or(ComparisonLimit::InvalidRuleIdentity(side))?;
        if indexed.insert(id, check).is_some() {
            return Err(ComparisonLimit::InvalidRuleIdentity(side));
        }
    }
    Ok(indexed)
}

fn compare_check<'a>(
    rule_id: &str,
    baseline: Option<&'a ReportCheck>,
    current: Option<&'a ReportCheck>,
) -> Result<Vec<FindingChange<'a>>, ComparisonLimit> {
    let baseline = completed(baseline, RunSide::Baseline)?;
    let current = completed(current, RunSide::Current)?;
    let baseline_version = rule_version(baseline, RunSide::Baseline)?;
    let current_version = rule_version(current, RunSide::Current)?;
    if baseline_version != current_version {
        return Err(ComparisonLimit::RuleVersionMismatch);
    }
    let rule =
        Rule::version_one(rule_id, baseline_version).ok_or(ComparisonLimit::FindingSemantics)?;
    let baseline_policy = policy(baseline, rule, RunSide::Baseline)?;
    if baseline_policy != policy(current, rule, RunSide::Current)? {
        return Err(ComparisonLimit::PolicyMismatch);
    }
    finding::changes(rule, baseline_policy.1, baseline, current)
        .ok_or(ComparisonLimit::FindingSemantics)
}

fn completed(check: Option<&ReportCheck>, side: RunSide) -> Result<&ReportCheck, ComparisonLimit> {
    let check = check.ok_or(ComparisonLimit::CheckNotSelected(side))?;
    match check.outcome {
        ReportOutcome::Passed | ReportOutcome::Findings => Ok(check),
        outcome => Err(ComparisonLimit::IncompleteCheck(side, outcome)),
    }
}

fn rule_version(check: &ReportCheck, side: RunSide) -> Result<&str, ComparisonLimit> {
    check
        .context
        .rule_version
        .as_deref()
        .filter(|version| is_public_label(version))
        .ok_or(ComparisonLimit::RuleVersionMissing(side))
}

fn policy(check: &ReportCheck, rule: Rule, side: RunSide) -> Result<(&str, &str), ComparisonLimit> {
    let missing = ComparisonLimit::PolicyMissing(side);
    let id = check
        .context
        .policy_id
        .as_deref()
        .filter(|id| is_public_label(id))
        .ok_or(missing)?;
    let revision = check
        .context
        .policy_revision
        .as_deref()
        .and_then(public_policy_revision)
        .filter(|revision| revision.starts_with(rule.policy_format()))
        .ok_or(missing)?;
    Ok((id, revision))
}
