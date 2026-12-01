use std::collections::HashSet;
use std::error::Error;
use std::fmt;
use std::num::NonZeroU64;

use crate::model::{ActiveFile, Metadata};

use super::ratio::Ratio;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileSizeError {
    ByteCountOverflow,
    FileCountOverflow,
    DuplicatePath,
}

impl fmt::Display for FileSizeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::ByteCountOverflow => "The measured file-byte total exceeds u64 capacity",
            Self::FileCountOverflow => "The observed file count exceeds u64 capacity",
            Self::DuplicatePath => "The active inventory contains duplicate file paths",
        })
    }
}

impl Error for FileSizeError {}

/// Nearest-rank percentiles, including zero-byte files. Absent for an empty
/// measured population. For n values, percentile p selects ceil(p*n/100)-1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileSizeDistribution {
    pub min_bytes: u64,
    pub p50_bytes: u64,
    pub p95_bytes: u64,
    pub p99_bytes: u64,
    pub max_bytes: u64,
}

/// All byte totals, small-file measurements and percentiles describe only files
/// with complete sizes. Outer Metadata coverage describes table-wide completeness.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileSizeProfile {
    pub observed_file_count: u64,
    pub measured_file_count: u64,
    pub unmeasured_file_count: u64,
    pub measured_bytes: u64,
    pub small_file_count: u64,
    pub small_file_bytes: u64,
    pub distribution: Option<FileSizeDistribution>,
}

impl FileSizeProfile {
    /// None means there are no measured files, not a zero share.
    pub fn measured_count_share(&self) -> Option<Ratio> {
        NonZeroU64::new(self.measured_file_count)
            .map(|denominator| Ratio::new(self.small_file_count, denominator))
    }

    /// None means total measured bytes are zero, so the byte share is undefined.
    pub fn measured_byte_share(&self) -> Option<Ratio> {
        NonZeroU64::new(self.measured_bytes)
            .map(|denominator| Ratio::new(self.small_file_bytes, denominator))
    }

    /// Coverage among observed inventory entries, not among uncollected files.
    pub fn observed_size_coverage(&self) -> Option<Ratio> {
        NonZeroU64::new(self.observed_file_count)
            .map(|denominator| Ratio::new(self.measured_file_count, denominator))
    }
}

/// Profile complete file sizes without treating partial sizes as exact values.
/// A small file is strictly smaller than the provided positive byte cutoff.
/// No file contents or source statistics other than size are required.
pub fn profile_file_sizes(
    inventory: &Metadata<Vec<ActiveFile>>,
    cutoff_bytes: NonZeroU64,
) -> Result<Metadata<FileSizeProfile>, FileSizeError> {
    let (files, inventory_reason) = match inventory {
        Metadata::Unavailable(reason) => return Ok(Metadata::Unavailable(reason.clone())),
        Metadata::Complete(files) => (files, None),
        Metadata::Partial { value, reason } => (value, Some(reason.as_str())),
    };
    let observed_file_count =
        u64::try_from(files.len()).map_err(|_| FileSizeError::FileCountOverflow)?;
    let mut paths = HashSet::with_capacity(files.len());
    let mut sizes = Vec::with_capacity(files.len());
    let (mut measured_bytes, mut small_file_bytes, mut small_file_count) = (0_u64, 0_u64, 0_u64);
    for file in files {
        if !paths.insert(&file.path) {
            return Err(FileSizeError::DuplicatePath);
        }
        if let Some(&size) = file.size_bytes.complete_value() {
            measured_bytes = measured_bytes
                .checked_add(size)
                .ok_or(FileSizeError::ByteCountOverflow)?;
            if size < cutoff_bytes.get() {
                small_file_count += 1;
                small_file_bytes = small_file_bytes
                    .checked_add(size)
                    .ok_or(FileSizeError::ByteCountOverflow)?;
            }
            sizes.push(size);
        }
    }
    sizes.sort_unstable();
    let measured_file_count =
        u64::try_from(sizes.len()).map_err(|_| FileSizeError::FileCountOverflow)?;
    let distribution = sizes
        .first()
        .zip(sizes.last())
        .map(|(&min_bytes, &max_bytes)| {
            let percentile =
                |p: u128| sizes[((sizes.len() as u128 * p).div_ceil(100) - 1) as usize];
            FileSizeDistribution {
                min_bytes,
                p50_bytes: percentile(50),
                p95_bytes: percentile(95),
                p99_bytes: percentile(99),
                max_bytes,
            }
        });
    let profile = FileSizeProfile {
        observed_file_count,
        measured_file_count,
        unmeasured_file_count: observed_file_count - measured_file_count,
        measured_bytes,
        small_file_count,
        small_file_bytes,
        distribution,
    };
    if inventory_reason.is_some() || profile.unmeasured_file_count > 0 {
        let reason = format!(
            "{} of {} observed files have complete sizes. {}",
            measured_file_count,
            observed_file_count,
            inventory_reason
                .unwrap_or("The active inventory is complete but some file sizes are not.")
        );
        Ok(Metadata::Partial {
            value: profile,
            reason,
        })
    } else {
        Ok(Metadata::Complete(profile))
    }
}
