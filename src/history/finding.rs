use std::{
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet},
    fmt,
    num::NonZeroU64,
};

use crate::report::{
    ReportCheck, ReportComparison, ReportFinding, ReportMetadata, ReportMetric, ReportThreshold,
};

/// Stable diagnostic meaning within supported rule versions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FindingKind {
    SmallFiles,
    UpdateRecency,
    TinyPartitions,
    PartitionConcentration,
}

impl fmt::Display for FindingKind {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::SmallFiles => "Small files",
            Self::UpdateRecency => "Overdue commit",
            Self::TinyPartitions => "Tiny partitions",
            Self::PartitionConcentration => "Partition concentration",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindingStatus {
    New,
    Resolved,
    Persistent,
    Changed,
    Worsened,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeasuredValue {
    Ratio {
        numerator: u64,
        denominator: NonZeroU64,
    },
    DurationMillis(u64),
}

impl MeasuredValue {
    fn compare(self, other: Self) -> Option<Ordering> {
        match (self, other) {
            (
                Self::Ratio {
                    numerator: a,
                    denominator: b,
                },
                Self::Ratio {
                    numerator: c,
                    denominator: d,
                },
            ) => Some(
                (u128::from(a) * u128::from(d.get())).cmp(&(u128::from(c) * u128::from(b.get()))),
            ),
            (Self::DurationMillis(a), Self::DurationMillis(b)) => Some(a.cmp(&b)),
            _ => None,
        }
    }
}

impl fmt::Display for MeasuredValue {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ratio {
                numerator,
                denominator,
            } => write!(out, "{numerator}/{denominator}"),
            Self::DurationMillis(value) => write!(out, "{value} ms"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FindingObservation<'a> {
    pub finding: &'a ReportFinding,
    pub metric: &'static str,
    pub value: MeasuredValue,
}

#[derive(Debug, PartialEq, Eq)]
pub struct FindingChange<'a> {
    pub kind: FindingKind,
    pub status: FindingStatus,
    pub baseline: Option<FindingObservation<'a>>,
    pub current: Option<FindingObservation<'a>>,
}

#[derive(Clone, Copy)]
pub(super) enum Rule {
    SmallFiles,
    Recency,
    Partitions,
}

impl Rule {
    pub(super) fn version_one(id: &str, version: &str) -> Option<Self> {
        match (id, version) {
            ("layout.small-files", "1") => Some(Self::SmallFiles),
            ("updates.recency", "1") => Some(Self::Recency),
            ("layout.partitions", "1") => Some(Self::Partitions),
            _ => None,
        }
    }

    pub(super) fn policy_format(self) -> &'static str {
        match self {
            Self::SmallFiles => "small-files/v1;",
            Self::Recency => "recency/v1;",
            Self::Partitions => "partitions/v1;",
        }
    }

    fn decision(self, metric: &str) -> Option<(FindingKind, &'static str)> {
        use FindingKind::{PartitionConcentration, SmallFiles, TinyPartitions, UpdateRecency};
        match (self, metric) {
            (Self::SmallFiles, "small_file_count_share") => {
                Some((SmallFiles, "small_file_count_share"))
            }
            (Self::SmallFiles, "small_file_byte_share") => {
                Some((SmallFiles, "small_file_byte_share"))
            }
            (Self::Recency, "commit_age_millis") => Some((UpdateRecency, "commit_age_millis")),
            (Self::Partitions, "tiny_partition_share") => {
                Some((TinyPartitions, "tiny_partition_share"))
            }
            (Self::Partitions, "largest_partition_file_share") => {
                Some((PartitionConcentration, "largest_partition_file_share"))
            }
            (Self::Partitions, "largest_partition_byte_share") => {
                Some((PartitionConcentration, "largest_partition_byte_share"))
            }
            _ => None,
        }
    }
}

pub(super) fn changes<'a>(
    rule: Rule,
    revision: &str,
    baseline: &'a ReportCheck,
    current: &'a ReportCheck,
) -> Option<Vec<FindingChange<'a>>> {
    let basis = revision
        .split(';')
        .find_map(|setting| setting.strip_prefix("basis="));
    let baseline = observations(rule, basis, baseline)?;
    let current = observations(rule, basis, current)?;
    let kinds: BTreeSet<_> = baseline.keys().chain(current.keys()).copied().collect();
    kinds
        .into_iter()
        .map(|kind| {
            let before = baseline.get(&kind).copied();
            let after = current.get(&kind).copied();
            let status = match (before, after) {
                (None, Some(_)) => FindingStatus::New,
                (Some(_), None) => FindingStatus::Resolved,
                (Some(before), Some(after)) => change_status(before, after)?,
                (None, None) => unreachable!("a kind came from a finding in one run"),
            };
            Some(FindingChange {
                kind,
                status,
                baseline: before,
                current: after,
            })
        })
        .collect()
}

fn observations<'a>(
    rule: Rule,
    basis: Option<&str>,
    check: &'a ReportCheck,
) -> Option<BTreeMap<FindingKind, FindingObservation<'a>>> {
    let mut observations = BTreeMap::new();
    for finding in &check.findings {
        let mut decisions = finding.thresholds.iter().filter_map(|threshold| {
            rule.decision(&threshold.metric)
                .map(|decision| (threshold, decision))
        });
        let (threshold, (kind, metric)) = decisions.next()?;
        if decisions.next().is_some()
            || (matches!(
                kind,
                FindingKind::SmallFiles | FindingKind::PartitionConcentration
            ) && basis != Some(metric))
        {
            return None;
        }
        let mut evidence = check.evidence.iter().filter(|item| item.metric == metric);
        let ReportMetadata::Complete { value } = &evidence.next()?.value else {
            return None;
        };
        if evidence.next().is_some() {
            return None;
        }
        let value = measure(kind, value)?;
        if !meets_threshold(kind, value, threshold)? {
            return None;
        }
        let observation = FindingObservation {
            finding,
            metric,
            value,
        };
        if observations.insert(kind, observation).is_some() {
            return None;
        }
    }
    Some(observations)
}

fn meets_threshold(
    kind: FindingKind,
    value: MeasuredValue,
    threshold: &ReportThreshold,
) -> Option<bool> {
    let order = value.compare(measure(kind, &threshold.value)?)?;
    match (kind, threshold.comparison) {
        (FindingKind::UpdateRecency, ReportComparison::GreaterThan) => Some(order.is_gt()),
        (
            FindingKind::SmallFiles
            | FindingKind::TinyPartitions
            | FindingKind::PartitionConcentration,
            ReportComparison::GreaterThanOrEqual,
        ) => Some(order.is_ge()),
        _ => None,
    }
}

fn measure(kind: FindingKind, value: &ReportMetric) -> Option<MeasuredValue> {
    match (kind, value) {
        (FindingKind::UpdateRecency, ReportMetric::DurationMs { value }) => {
            Some(MeasuredValue::DurationMillis(value.0))
        }
        (
            FindingKind::SmallFiles
            | FindingKind::TinyPartitions
            | FindingKind::PartitionConcentration,
            ReportMetric::Ratio {
                numerator,
                denominator,
            },
        ) if numerator.0 <= denominator.0.get() => Some(MeasuredValue::Ratio {
            numerator: numerator.0,
            denominator: denominator.0,
        }),
        _ => None,
    }
}

fn change_status(
    before: FindingObservation<'_>,
    after: FindingObservation<'_>,
) -> Option<FindingStatus> {
    if before.metric != after.metric || before.finding.thresholds != after.finding.thresholds {
        return None;
    }
    let severity = after.finding.severity.cmp(&before.finding.severity);
    let evidence = after.value.compare(before.value)?;
    match (severity, evidence) {
        (Ordering::Greater, Ordering::Greater | Ordering::Equal)
        | (Ordering::Equal, Ordering::Greater) => Some(FindingStatus::Worsened),
        (Ordering::Equal, Ordering::Equal) => Some(FindingStatus::Persistent),
        _ => Some(FindingStatus::Changed),
    }
}
