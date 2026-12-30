use crate::checks::{
    partitions::PartitionPolicy, recency::RecencyPolicy, small_files::SmallFilePolicy,
};

/// Validated policies selected for a diagnostic run. A missing policy disables
/// that rule. A programmatic caller can select no rules.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RulePolicies {
    small_files: Option<SmallFilePolicy>,
    recency: Option<RecencyPolicy>,
    partitions: Option<PartitionPolicy>,
}

impl RulePolicies {
    pub fn new(
        small_files: Option<SmallFilePolicy>,
        recency: Option<RecencyPolicy>,
        partitions: Option<PartitionPolicy>,
    ) -> Self {
        Self {
            small_files,
            recency,
            partitions,
        }
    }

    pub fn small_files(&self) -> Option<&SmallFilePolicy> {
        self.small_files.as_ref()
    }

    pub fn recency(&self) -> Option<&RecencyPolicy> {
        self.recency.as_ref()
    }

    pub fn partitions(&self) -> Option<&PartitionPolicy> {
        self.partitions.as_ref()
    }

    pub fn is_empty(&self) -> bool {
        self.small_files.is_none() && self.recency.is_none() && self.partitions.is_none()
    }
}
