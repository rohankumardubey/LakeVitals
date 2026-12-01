use std::collections::{BTreeMap, HashSet};
use std::num::NonZeroU64;

use crate::model::{ActiveFile, Metadata, UnavailableMetadata, UnavailableReason};

use super::super::{distribution::summarize, file_sizes::FileSizeError};
use super::{PartitionError, PartitionKey, PartitionProfile, PartitionStats};

/// Group complete keys in declared column order and measure complete sizes.
/// No paths are parsed and no storage is read. Incomplete keys/sizes or inventory
/// retain observed-subset measurements with partial coverage.
pub fn profile_partitions(
    partition_columns: &Metadata<Vec<String>>,
    inventory: &Metadata<Vec<ActiveFile>>,
    tiny_cutoff_bytes: NonZeroU64,
) -> Result<Metadata<PartitionProfile>, PartitionError> {
    let columns = match partition_columns {
        Metadata::Unavailable(reason) => return Ok(Metadata::Unavailable(reason.clone())),
        Metadata::Partial { reason, .. } => {
            return Ok(unavailable(format!(
                "Complete partition column declarations are required for grouping. {reason}"
            )));
        }
        Metadata::Complete(columns) if columns.is_empty() => {
            return Ok(unavailable(
                "Partition-layout checks do not apply to an unpartitioned table".into(),
            ));
        }
        Metadata::Complete(columns) => columns,
    };
    let mut names = HashSet::with_capacity(columns.len());
    if columns
        .iter()
        .any(|name| name.is_empty() || !names.insert(name))
    {
        return Err(PartitionError::InvalidColumns);
    }
    let (files, inventory_reason) = match inventory {
        Metadata::Unavailable(reason) => return Ok(Metadata::Unavailable(reason.clone())),
        Metadata::Partial { value, reason } => (value, Some(reason.as_str())),
        Metadata::Complete(files) => (files, None),
    };
    let observed_file_count = count(files.len())?;
    let mut paths = HashSet::with_capacity(files.len());
    let mut partitions: BTreeMap<PartitionKey, PartitionStats> = BTreeMap::new();
    let (mut grouped_file_count, mut measured_file_count, mut measured_bytes) =
        (0_u64, 0_u64, 0_u64);
    for file in files {
        if !paths.insert(&file.path) {
            return Err(FileSizeError::DuplicatePath.into());
        }
        let Some(values) = file.partition_values.complete_value() else {
            continue;
        };
        if values.len() != columns.len() || columns.iter().any(|name| !values.contains_key(name)) {
            return Err(PartitionError::PartitionKeysMismatch);
        }
        let key = PartitionKey {
            values: columns.iter().map(|name| values[name].clone()).collect(),
        };
        let group = partitions.entry(key).or_default();
        // All counts are bounded by the validated observed_file_count.
        group.file_count += 1;
        grouped_file_count += 1;
        if let Some(&size) = file.size_bytes.complete_value() {
            group.measured_bytes = group
                .measured_bytes
                .checked_add(size)
                .ok_or(FileSizeError::ByteCountOverflow)?;
            measured_bytes = measured_bytes
                .checked_add(size)
                .ok_or(FileSizeError::ByteCountOverflow)?;
            group.measured_file_count += 1;
            measured_file_count += 1;
        }
    }
    let mut file_counts: Vec<_> = partitions.values().map(|group| group.file_count).collect();
    let mut byte_counts: Vec<_> = partitions
        .values()
        .filter_map(PartitionStats::complete_bytes)
        .collect();
    let tiny_partition_count = count(
        byte_counts
            .iter()
            .filter(|&&bytes| bytes < tiny_cutoff_bytes.get())
            .count(),
    )?;
    let profile = PartitionProfile {
        columns: columns.clone(),
        observed_file_count,
        grouped_file_count,
        measured_file_count,
        measured_bytes,
        observed_partition_count: count(partitions.len())?,
        fully_sized_partition_count: count(byte_counts.len())?,
        tiny_partition_count,
        partitions,
        file_count_distribution: summarize(&mut file_counts),
        byte_distribution: summarize(&mut byte_counts),
    };
    if inventory_reason.is_some()
        || grouped_file_count != observed_file_count
        || measured_file_count != grouped_file_count
    {
        Ok(Metadata::Partial {
            value: profile,
            reason: format!(
                "{grouped_file_count} of {observed_file_count} observed files have complete partition keys; {measured_file_count} of {grouped_file_count} grouped files have complete sizes. {}",
                inventory_reason.unwrap_or("The active inventory is complete; missing or partial keys/sizes were excluded from measurements.")
            ),
        })
    } else {
        Ok(Metadata::Complete(profile))
    }
}

fn count(value: usize) -> Result<u64, FileSizeError> {
    u64::try_from(value).map_err(|_| FileSizeError::FileCountOverflow)
}

fn unavailable(detail: String) -> Metadata<PartitionProfile> {
    Metadata::Unavailable(UnavailableMetadata {
        reason: UnavailableReason::NotCollected,
        detail,
    })
}
