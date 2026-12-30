use crate::{
    checks::{
        partitions::{PartitionPolicy, evaluate_partitions},
        recency::{RecencyPolicy, evaluate_update_recency},
        small_files::{SmallFilePolicy, evaluate_small_files},
    },
    model::{
        CheckAssessment, CheckContext, DiagnosticError, NormalizedSnapshot, ScanError,
        TableAssessment, TableIdentity, UnixMillis,
    },
};

use super::{DiagnosticDetails, DiagnosticResult, DiagnosticRun, RulePolicies, TableDiagnostics};

/// A caller-supplied snapshot or the source error that prevented loading it.
#[derive(Debug)]
pub enum DiagnosticInput<'a> {
    Loaded(&'a NormalizedSnapshot),
    SourceFailed {
        table: TableIdentity,
        error: ScanError,
    },
}

/// All evaluations use one caller-supplied time. The runner has no clock,
/// source reader, or report writer.
pub struct DiagnosticRunner<'a> {
    policies: &'a RulePolicies,
    assessed_at: UnixMillis,
}

impl<'a> DiagnosticRunner<'a> {
    pub fn new(policies: &'a RulePolicies, assessed_at: UnixMillis) -> Self {
        Self {
            policies,
            assessed_at,
        }
    }

    /// Preserve the order of requested tables, including failures.
    pub fn run<'snapshot>(
        &self,
        inputs: impl IntoIterator<Item = DiagnosticInput<'snapshot>>,
    ) -> DiagnosticRun {
        let tables = inputs
            .into_iter()
            .map(|input| match input {
                DiagnosticInput::Loaded(snapshot) => self.evaluate_snapshot(snapshot),
                DiagnosticInput::SourceFailed { table, error } => self.source_failed(table, error),
            })
            .collect();
        DiagnosticRun::new(self.assessed_at, tables)
    }

    /// Evaluate each selected policy over the same snapshot. Disabled rules
    /// have no result. Evaluation errors are isolated to the rule that failed.
    pub fn evaluate_snapshot(&self, snapshot: &NormalizedSnapshot) -> TableDiagnostics {
        TableAssessment::Assessed {
            snapshot: snapshot.identity.clone(),
            checks: self
                .selection()
                .map(|rule| rule.evaluate(snapshot, self.assessed_at))
                .collect(),
        }
    }

    /// Record a sanitized adapter error and the policies that could not run.
    pub fn source_failed(&self, table: TableIdentity, error: ScanError) -> TableDiagnostics {
        TableAssessment::Failed {
            table,
            error,
            skipped_checks: self.selection().map(SelectedRule::context).collect(),
        }
    }

    // Keep the published order shared by loaded and failed tables.
    fn selection(&self) -> impl Iterator<Item = SelectedRule<'_>> {
        [
            self.policies.small_files().map(SelectedRule::SmallFiles),
            self.policies.recency().map(SelectedRule::Recency),
            self.policies.partitions().map(SelectedRule::Partitions),
        ]
        .into_iter()
        .flatten()
    }
}

#[derive(Clone, Copy)]
enum SelectedRule<'a> {
    SmallFiles(&'a SmallFilePolicy),
    Recency(&'a RecencyPolicy),
    Partitions(&'a PartitionPolicy),
}

impl SelectedRule<'_> {
    fn context(self) -> CheckContext {
        match self {
            Self::SmallFiles(policy) => policy.context(),
            Self::Recency(policy) => policy.context(),
            Self::Partitions(policy) => policy.context(),
        }
    }

    fn evaluate(self, snapshot: &NormalizedSnapshot, assessed_at: UnixMillis) -> DiagnosticResult {
        let result: Result<_, DiagnosticError> = match self {
            Self::SmallFiles(policy) => evaluate_small_files(snapshot, policy)
                .map(|result| {
                    (
                        result.assessment,
                        DiagnosticDetails::SmallFiles(result.profile),
                    )
                })
                .map_err(Into::into),
            Self::Recency(policy) => evaluate_update_recency(snapshot, policy, assessed_at)
                .map(|result| {
                    (
                        result.assessment,
                        DiagnosticDetails::Recency {
                            age_millis: result.age_millis,
                        },
                    )
                })
                .map_err(Into::into),
            Self::Partitions(policy) => evaluate_partitions(snapshot, policy)
                .map(|result| {
                    (
                        result.assessment,
                        DiagnosticDetails::Partitions(result.profile),
                    )
                })
                .map_err(Into::into),
        };
        match result {
            Ok((assessment, details)) => DiagnosticResult {
                assessment,
                details: Some(details),
            },
            Err(error) => DiagnosticResult {
                assessment: CheckAssessment::failed(self.context(), error),
                details: None,
            },
        }
    }
}
