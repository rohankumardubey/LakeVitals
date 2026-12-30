use crate::model::CheckOutcome;

/// Counts of table requests, including repeated requests for the same identity.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TableCounts {
    pub loaded: usize,
    pub failed: usize,
    pub loaded_without_selected_checks: usize,
    /// Loaded tables with at least one completed check, whether passed or findings.
    pub with_completed_checks: usize,
}

impl TableCounts {
    /// Denominator for table coverage.
    pub fn requested(self) -> usize {
        self.loaded + self.failed
    }
}

/// Mutually exclusive coverage buckets for selected table/rule pairs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CheckCounts {
    pub passed: usize,
    /// Completed checks with one or more findings. Counts checks, not findings.
    pub with_findings: usize,
    pub partial: usize,
    /// Includes unavailable evidence and rules that did not apply.
    pub not_assessed: usize,
    pub errors: usize,
    /// Configured checks that could not run because their table failed to load.
    pub skipped_source_failure: usize,
}

impl CheckCounts {
    /// Denominator for check coverage, including selected checks on failed
    /// tables. Disabled rules do not appear in the denominator.
    pub fn selected(self) -> usize {
        self.on_loaded_tables() + self.skipped_source_failure
    }

    /// Selected checks that have an outcome on a loaded table.
    pub fn on_loaded_tables(self) -> usize {
        self.completed() + self.partial + self.not_assessed + self.errors
    }

    /// Checks with complete evidence and a passed or findings outcome.
    pub fn completed(self) -> usize {
        self.passed + self.with_findings
    }

    /// Record one outcome and indicate whether it completed.
    pub(super) fn record(&mut self, outcome: &CheckOutcome) -> bool {
        let (bucket, completed) = match outcome {
            CheckOutcome::Passed => (&mut self.passed, true),
            CheckOutcome::Findings => (&mut self.with_findings, true),
            CheckOutcome::Partial { .. } => (&mut self.partial, false),
            CheckOutcome::NotAssessed(_) => (&mut self.not_assessed, false),
            CheckOutcome::Error(_) => (&mut self.errors, false),
        };
        *bucket += 1;
        completed
    }
}
