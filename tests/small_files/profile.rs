use std::num::NonZeroU64;

use lakevitals::checks::file_sizes::{FileSizeDistribution, FileSizeError, profile_file_sizes};
use lakevitals::model::{Metadata, UnavailableReason};

use super::snapshots::{ratio, snapshot, unavailable};

#[test]
fn unsorted_sizes_produce_exact_shares_totals_and_nearest_rank_percentiles() {
    let sizes: Vec<_> = (1..=100).rev().collect();
    let source = snapshot(&sizes);
    let result =
        profile_file_sizes(&source.metadata.active_files, NonZeroU64::new(51).unwrap()).unwrap();
    let profile = result.complete_value().unwrap();
    assert_eq!(profile.observed_file_count, 100);
    assert_eq!(profile.measured_file_count, 100);
    assert_eq!(profile.unmeasured_file_count, 0);
    assert_eq!(profile.measured_bytes, 5_050);
    assert_eq!(profile.small_file_count, 50);
    assert_eq!(profile.small_file_bytes, 1_275);
    assert_eq!(profile.measured_count_share(), Some(ratio(50, 100)));
    assert_eq!(profile.measured_byte_share(), Some(ratio(1_275, 5_050)));
    assert_eq!(profile.observed_size_coverage(), Some(ratio(100, 100)));
    assert_eq!(
        profile.distribution,
        Some(FileSizeDistribution {
            min_bytes: 1,
            p50_bytes: 50,
            p95_bytes: 95,
            p99_bytes: 99,
            max_bytes: 100
        })
    );
}

#[test]
fn zero_sizes_and_even_population_use_documented_rank_and_exclusive_cutoff() {
    let source = snapshot(&[30, 0, 20, 10]);
    let result =
        profile_file_sizes(&source.metadata.active_files, NonZeroU64::new(20).unwrap()).unwrap();
    let profile = result.complete_value().unwrap();
    assert_eq!(profile.small_file_count, 2);
    assert_eq!(profile.small_file_bytes, 10);
    assert_eq!(profile.distribution.unwrap().p50_bytes, 10);
    assert_eq!(profile.distribution.unwrap().min_bytes, 0);
}

#[test]
fn partial_sizes_are_excluded_rather_than_treated_as_exact_sizes_or_zeroes() {
    let mut source = snapshot(&[10, 1, 0]);
    if let Metadata::Complete(files) = &mut source.metadata.active_files {
        files[1].size_bytes = Metadata::Partial {
            value: 1,
            reason: "Only part of this size is known".into(),
        };
        files[2].size_bytes = unavailable(UnavailableReason::Unsupported);
    }
    let result =
        profile_file_sizes(&source.metadata.active_files, NonZeroU64::new(20).unwrap()).unwrap();
    assert!(matches!(result, Metadata::Partial { .. }));
    let profile = result.collected_value().unwrap();
    assert_eq!(profile.observed_file_count, 3);
    assert_eq!(profile.measured_file_count, 1);
    assert_eq!(profile.unmeasured_file_count, 2);
    assert_eq!(profile.measured_bytes, 10);
    assert_eq!(profile.small_file_count, 1);
    assert_eq!(profile.observed_size_coverage(), Some(ratio(1, 3)));
    assert_eq!(profile.distribution.unwrap().p99_bytes, 10);
}

#[test]
fn overflow_and_duplicate_paths_fail_instead_of_returning_misleading_metrics() {
    let source = snapshot(&[u64::MAX, 1]);
    assert_eq!(
        profile_file_sizes(&source.metadata.active_files, NonZeroU64::new(2).unwrap()),
        Err(FileSizeError::ByteCountOverflow)
    );
    let mut duplicate = snapshot(&[1, 2]);
    if let Metadata::Complete(files) = &mut duplicate.metadata.active_files {
        files[1].path = files[0].path.clone();
    }
    assert_eq!(
        profile_file_sizes(
            &duplicate.metadata.active_files,
            NonZeroU64::new(2).unwrap()
        ),
        Err(FileSizeError::DuplicatePath)
    );
}
