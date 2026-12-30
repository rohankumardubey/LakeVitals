use serde::{Deserialize, Serialize};

use crate::diagnostics::DiagnosticDetails;

use super::{Integer, ReportMetadata};

/// Bounded measurements are independent of the number of active files or keys.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ReportDetails {
    SmallFiles {
        profile: ReportMetadata<FileInventory>,
    },
    Recency {
        age_ms: ReportMetadata<Integer<u64>>,
    },
    Partitions {
        profile: ReportMetadata<PartitionInventory>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileInventory {
    pub observed_files: Integer<u64>,
    pub sized_files: Integer<u64>,
    pub unsized_files: Integer<u64>,
    pub measured_bytes: Integer<u64>,
    pub small_files: Integer<u64>,
    pub small_file_bytes: Integer<u64>,
    pub file_bytes: Option<Distribution>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartitionInventory {
    pub observed_files: Integer<u64>,
    pub grouped_files: Integer<u64>,
    pub sized_files: Integer<u64>,
    pub measured_bytes: Integer<u64>,
    pub observed_partitions: Integer<u64>,
    pub fully_sized_partitions: Integer<u64>,
    pub tiny_partitions: Integer<u64>,
    pub files_per_partition: Option<Distribution>,
    pub bytes_per_partition: Option<Distribution>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Distribution {
    pub min: Integer<u64>,
    pub p50: Integer<u64>,
    pub p95: Integer<u64>,
    pub p99: Integer<u64>,
    pub max: Integer<u64>,
}

impl Distribution {
    fn new(min: u64, p50: u64, p95: u64, p99: u64, max: u64) -> Self {
        Self {
            min: Integer(min),
            p50: Integer(p50),
            p95: Integer(p95),
            p99: Integer(p99),
            max: Integer(max),
        }
    }
}

impl From<crate::checks::distribution::Distribution> for Distribution {
    fn from(item: crate::checks::distribution::Distribution) -> Self {
        Self::new(item.min, item.p50, item.p95, item.p99, item.max)
    }
}

impl From<&DiagnosticDetails> for ReportDetails {
    fn from(details: &DiagnosticDetails) -> Self {
        match details {
            DiagnosticDetails::SmallFiles(profile) => Self::SmallFiles {
                profile: ReportMetadata::project(profile, |item| FileInventory {
                    observed_files: Integer(item.observed_file_count),
                    sized_files: Integer(item.measured_file_count),
                    unsized_files: Integer(item.unmeasured_file_count),
                    measured_bytes: Integer(item.measured_bytes),
                    small_files: Integer(item.small_file_count),
                    small_file_bytes: Integer(item.small_file_bytes),
                    file_bytes: item.distribution.map(|d| {
                        Distribution::new(
                            d.min_bytes,
                            d.p50_bytes,
                            d.p95_bytes,
                            d.p99_bytes,
                            d.max_bytes,
                        )
                    }),
                }),
            },
            DiagnosticDetails::Recency { age_millis } => Self::Recency {
                age_ms: ReportMetadata::project(age_millis, |value| Integer(*value)),
            },
            DiagnosticDetails::Partitions(profile) => Self::Partitions {
                profile: ReportMetadata::project(profile, |item| PartitionInventory {
                    observed_files: Integer(item.observed_file_count),
                    grouped_files: Integer(item.grouped_file_count),
                    sized_files: Integer(item.measured_file_count),
                    measured_bytes: Integer(item.measured_bytes),
                    observed_partitions: Integer(item.observed_partition_count),
                    fully_sized_partitions: Integer(item.fully_sized_partition_count),
                    tiny_partitions: Integer(item.tiny_partition_count),
                    files_per_partition: item.file_count_distribution.map(Into::into),
                    bytes_per_partition: item.byte_distribution.map(Into::into),
                }),
            },
        }
    }
}
