use std::collections::BTreeMap;
use std::num::NonZeroU64;

use super::super::{distribution::Distribution, ratio::Ratio};

/// Values correspond positionally to `PartitionProfile::columns`.
/// SQL null (`None`) is distinct from a literal string such as "null".
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PartitionKey {
    pub values: Vec<Option<String>>,
}

/// Counts and byte subtotals among the observed files assigned to one group.
/// The enclosing profile's coverage applies even when all group sizes are known.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PartitionStats {
    pub file_count: u64,
    pub measured_file_count: u64,
    pub measured_bytes: u64,
}

impl PartitionStats {
    /// None means some observed sizes are unknown, not that total bytes are zero.
    pub fn complete_bytes(&self) -> Option<u64> {
        (self.measured_file_count == self.file_count).then_some(self.measured_bytes)
    }
}

/// All measurements describe observed groups. Partial coverage is never an
/// estimate of the full table. Byte samples/tiny candidates include only groups
/// whose observed files all have complete sizes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartitionProfile {
    pub columns: Vec<String>,
    pub observed_file_count: u64,
    pub grouped_file_count: u64,
    pub measured_file_count: u64,
    pub measured_bytes: u64,
    pub observed_partition_count: u64,
    pub fully_sized_partition_count: u64,
    pub tiny_partition_count: u64,
    pub partitions: BTreeMap<PartitionKey, PartitionStats>,
    /// File-count units across all observed groups.
    pub file_count_distribution: Option<Distribution>,
    /// Byte units across fully sized observed groups only.
    pub byte_distribution: Option<Distribution>,
}

impl PartitionProfile {
    /// Denominator: observed files, including entries without complete keys.
    pub fn observed_key_coverage(&self) -> Option<Ratio> {
        ratio(self.grouped_file_count, self.observed_file_count)
    }

    /// Denominator: files assigned to observed groups, not uncollected entries.
    pub fn grouped_size_coverage(&self) -> Option<Ratio> {
        ratio(self.measured_file_count, self.grouped_file_count)
    }

    pub fn measured_tiny_partition_share(&self) -> Option<Ratio> {
        ratio(self.tiny_partition_count, self.fully_sized_partition_count)
    }

    pub fn largest_partition_file_share(&self) -> Option<Ratio> {
        let largest = self
            .partitions
            .values()
            .map(|value| value.file_count)
            .max()?;
        ratio(largest, self.grouped_file_count)
    }

    /// Numerator and denominator use complete sizes of grouped files only.
    /// None means measured bytes are zero; it is never fabricated as a zero share.
    pub fn largest_partition_byte_share(&self) -> Option<Ratio> {
        let largest = self
            .partitions
            .values()
            .map(|value| value.measured_bytes)
            .max()?;
        ratio(largest, self.measured_bytes)
    }
}

fn ratio(numerator: u64, denominator: u64) -> Option<Ratio> {
    NonZeroU64::new(denominator).map(|denominator| Ratio::new(numerator, denominator))
}
