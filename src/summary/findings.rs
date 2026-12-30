use std::cmp::Reverse;

use crate::model::{CheckAssessment, Finding, SnapshotIdentity};

/// Zero-based positions in the original run. Repeated table or rule identities
/// remain independently addressable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct FindingPosition {
    pub table_index: usize,
    pub check_index: usize,
    pub finding_index: usize,
}

/// A finding and its original context, evidence, coverage and table revision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrioritizedFinding<'run> {
    pub position: FindingPosition,
    pub snapshot: &'run SnapshotIdentity,
    pub assessment: &'run CheckAssessment,
    pub finding: &'run Finding,
}

pub(super) fn prioritize(findings: &mut [PrioritizedFinding<'_>]) {
    findings.sort_unstable_by_key(|entry| {
        (
            Reverse(entry.finding.severity),
            entry.snapshot.table.id.as_str(),
            entry.snapshot.adapter.name.as_str(),
            entry.assessment.context().rule_id.as_str(),
            entry.position,
        )
    });
}
