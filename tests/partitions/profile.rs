use std::num::NonZeroU64;

use lakevitals::checks::distribution::Distribution;
use lakevitals::checks::file_sizes::FileSizeError;
use lakevitals::checks::partitions::{PartitionError, PartitionKey, profile_partitions};
use lakevitals::model::{Metadata, UnavailableMetadata, UnavailableReason};

use super::metadata::unavailable;
use super::support::{ratio, snapshot, with_keys};

#[test]
fn composite_keys_preserve_declared_order_nulls_and_separator_strings() {
    let mut source = with_keys(
        &["z", "a"],
        &[
            (&[None, Some("x")], 10),
            (&[Some("null"), Some("x")], 20),
            (&[Some("a|b"), Some("c")], 30),
            (&[Some("a"), Some("b|c")], 40),
            (&[Some(""), Some("x")], 50),
            (&[None, Some("x")], 60),
        ],
    );
    let cutoff = NonZeroU64::new(100).unwrap();
    let result = profile_partitions(
        &source.metadata.partition_columns,
        &source.metadata.active_files,
        cutoff,
    )
    .unwrap();
    let profile = result.complete_value().unwrap();
    assert_eq!(profile.columns, ["z", "a"]);
    assert_eq!(profile.observed_partition_count, 5);
    let null = &profile.partitions[&PartitionKey {
        values: vec![None, Some("x".into())],
    }];
    assert_eq!(null.file_count, 2);
    assert_eq!(null.complete_bytes(), Some(70));
    assert_eq!(profile.measured_bytes, 210);
    if let Metadata::Complete(files) = &mut source.metadata.active_files {
        files.reverse();
    }
    assert_eq!(
        result,
        profile_partitions(
            &source.metadata.partition_columns,
            &source.metadata.active_files,
            cutoff
        )
        .unwrap()
    );
    source.metadata.partition_columns = Metadata::Complete(vec!["a".into(), "z".into()]);
    let reordered = profile_partitions(
        &source.metadata.partition_columns,
        &source.metadata.active_files,
        cutoff,
    )
    .unwrap();
    let reordered = reordered.complete_value().unwrap();
    assert_eq!(
        reordered.partitions[&PartitionKey {
            values: vec![Some("x".into()), None]
        }],
        *null
    );
    assert_eq!(reordered.byte_distribution, profile.byte_distribution);
}

#[test]
fn per_partition_totals_distributions_and_shares_have_known_units_and_denominators() {
    let source = snapshot(&[
        ("a", 10),
        ("a", 20),
        ("b", 100),
        ("c", 0),
        ("c", 0),
        ("c", 0),
    ]);
    let result = profile_partitions(
        &source.metadata.partition_columns,
        &source.metadata.active_files,
        NonZeroU64::new(30).unwrap(),
    )
    .unwrap();
    let profile = result.complete_value().unwrap();
    assert_eq!(profile.observed_file_count, 6);
    assert_eq!(profile.grouped_file_count, 6);
    assert_eq!(profile.measured_file_count, 6);
    assert_eq!(profile.measured_bytes, 130);
    assert_eq!(
        profile.file_count_distribution,
        Some(Distribution {
            min: 1,
            p50: 2,
            p95: 3,
            p99: 3,
            max: 3
        })
    );
    assert_eq!(
        profile.byte_distribution,
        Some(Distribution {
            min: 0,
            p50: 30,
            p95: 100,
            p99: 100,
            max: 100
        })
    );
    assert_eq!(profile.tiny_partition_count, 1); // Exactly 30 bytes is not tiny.
    assert_eq!(profile.fully_sized_partition_count, 3);
    assert_eq!(profile.measured_tiny_partition_share(), Some(ratio(1, 3)));
    assert_eq!(profile.largest_partition_file_share(), Some(ratio(3, 6)));
    assert_eq!(
        profile.largest_partition_byte_share(),
        Some(ratio(100, 130))
    );
    assert_eq!(profile.observed_key_coverage(), Some(ratio(6, 6)));
    assert_eq!(profile.grouped_size_coverage(), Some(ratio(6, 6)));
}

#[test]
fn incomplete_sizes_are_subtotals_and_cannot_classify_a_group_as_tiny() {
    let mut source = snapshot(&[("a", 10), ("a", 90), ("b", 100), ("c", 0)]);
    if let Metadata::Complete(files) = &mut source.metadata.active_files {
        files[1].size_bytes = Metadata::Partial {
            value: 90,
            reason: "Incomplete size".into(),
        };
        files[2].size_bytes = unavailable(UnavailableReason::Unsupported);
    }
    let result = profile_partitions(
        &source.metadata.partition_columns,
        &source.metadata.active_files,
        NonZeroU64::new(100).unwrap(),
    )
    .unwrap();
    assert!(matches!(result, Metadata::Partial { .. }));
    let profile = result.collected_value().unwrap();
    assert_eq!(profile.measured_file_count, 2);
    assert_eq!(profile.measured_bytes, 10);
    assert_eq!(profile.fully_sized_partition_count, 1);
    assert_eq!(profile.tiny_partition_count, 1);
    assert_eq!(profile.measured_tiny_partition_share(), Some(ratio(1, 1)));
    assert_eq!(profile.grouped_size_coverage(), Some(ratio(2, 4)));
    assert_eq!(
        profile.partitions[&PartitionKey {
            values: vec![Some("a".into())]
        }]
            .complete_bytes(),
        None
    );
    assert_eq!(profile.byte_distribution.unwrap().max, 0);
}

#[test]
fn incomplete_keys_are_not_sql_nulls_or_invented_groups() {
    for reason in [
        UnavailableReason::Missing,
        UnavailableReason::Unsupported,
        UnavailableReason::Inaccessible,
        UnavailableReason::NotCollected,
    ] {
        let mut source = snapshot(&[("a", 10), ("b", 20)]);
        if let Metadata::Complete(files) = &mut source.metadata.active_files {
            files[0].partition_values = unavailable(reason);
            files[1].partition_values = Metadata::Partial {
                value: files[1].partition_values.complete_value().unwrap().clone(),
                reason: "Incomplete keys".into(),
            };
        }
        let result = profile_partitions(
            &source.metadata.partition_columns,
            &source.metadata.active_files,
            NonZeroU64::new(100).unwrap(),
        )
        .unwrap();
        assert!(matches!(result, Metadata::Partial { .. }));
        let profile = result.collected_value().unwrap();
        assert_eq!(profile.observed_file_count, 2);
        assert_eq!(profile.grouped_file_count, 0);
        assert_eq!(profile.observed_key_coverage(), Some(ratio(0, 2)));
        assert_eq!(profile.grouped_size_coverage(), None);
        assert_eq!(profile.partitions.len(), 0);
        assert_eq!(profile.byte_distribution, None);
        assert_eq!(profile.measured_tiny_partition_share(), None);
    }
}

#[test]
fn complete_malformed_keys_and_declarations_are_errors() {
    for keys in [vec![], vec!["region", "extra"], vec!["wrong"]] {
        let mut source = snapshot(&[("a", 10)]);
        if let Metadata::Complete(files) = &mut source.metadata.active_files {
            files[0].partition_values =
                Metadata::Complete(keys.into_iter().map(|key| (key.into(), None)).collect());
        }
        assert_eq!(
            profile_partitions(
                &source.metadata.partition_columns,
                &source.metadata.active_files,
                NonZeroU64::new(100).unwrap()
            ),
            Err(PartitionError::PartitionKeysMismatch)
        );
    }
    for columns in [vec!["region".into(), "region".into()], vec!["".into()]] {
        let source = snapshot(&[]);
        assert_eq!(
            profile_partitions(
                &Metadata::Complete(columns),
                &source.metadata.active_files,
                NonZeroU64::new(100).unwrap()
            ),
            Err(PartitionError::InvalidColumns)
        );
    }
}

#[test]
fn duplicate_paths_and_byte_overflow_are_detected_across_and_within_groups() {
    for rows in [
        vec![("a", u64::MAX), ("a", 1)],
        vec![("a", u64::MAX), ("b", 1)],
    ] {
        let source = snapshot(&rows);
        assert_eq!(
            profile_partitions(
                &source.metadata.partition_columns,
                &source.metadata.active_files,
                NonZeroU64::new(100).unwrap()
            ),
            Err(PartitionError::Inventory(FileSizeError::ByteCountOverflow))
        );
    }
    let mut source = snapshot(&[("a", 1), ("b", 1)]);
    if let Metadata::Complete(files) = &mut source.metadata.active_files {
        files[1].path = files[0].path.clone();
        files[0].partition_values = unavailable(UnavailableReason::Missing);
    }
    assert_eq!(
        profile_partitions(
            &source.metadata.partition_columns,
            &source.metadata.active_files,
            NonZeroU64::new(100).unwrap()
        ),
        Err(PartitionError::Inventory(FileSizeError::DuplicatePath))
    );
    let source = snapshot(&[("a", u64::MAX), ("b", 0)]);
    let result = profile_partitions(
        &source.metadata.partition_columns,
        &source.metadata.active_files,
        NonZeroU64::new(u64::MAX).unwrap(),
    )
    .unwrap();
    let profile = result.complete_value().unwrap();
    assert_eq!(profile.measured_bytes, u64::MAX);
    assert_eq!(
        profile.largest_partition_byte_share(),
        Some(ratio(u64::MAX, u64::MAX))
    );
    assert_eq!(profile.tiny_partition_count, 1);
}

#[test]
fn unavailable_inputs_keep_reasons_and_incomplete_declarations_are_not_grouped() {
    let source = snapshot(&[("a", 1)]);
    let cutoff = NonZeroU64::new(100).unwrap();
    for reason in [
        UnavailableReason::Missing,
        UnavailableReason::Unsupported,
        UnavailableReason::Inaccessible,
        UnavailableReason::NotCollected,
    ] {
        let expected = UnavailableMetadata {
            reason,
            detail: "Synthetic metadata is unavailable".into(),
        };
        assert_eq!(
            profile_partitions(&unavailable(reason), &source.metadata.active_files, cutoff)
                .unwrap(),
            Metadata::Unavailable(expected.clone())
        );
        assert_eq!(
            profile_partitions(
                &source.metadata.partition_columns,
                &unavailable(reason),
                cutoff
            )
            .unwrap(),
            Metadata::Unavailable(expected)
        );
    }
    let partial = Metadata::Partial {
        value: vec!["region".into()],
        reason: "Unknown full column list".into(),
    };
    assert!(
        matches!(profile_partitions(&partial, &source.metadata.active_files, cutoff).unwrap(), Metadata::Unavailable(reason) if reason.detail.contains("Unknown full column list"))
    );
    assert!(
        matches!(profile_partitions(&Metadata::Complete(vec![]), &source.metadata.active_files, cutoff).unwrap(), Metadata::Unavailable(reason) if reason.detail.contains("unpartitioned"))
    );
}

#[test]
fn partial_inventory_retains_its_reason_even_for_an_empty_subset() {
    for rows in [vec![], vec![("a", 1)]] {
        let source = snapshot(&rows);
        let inventory = Metadata::Partial {
            value: source
                .metadata
                .active_files
                .complete_value()
                .unwrap()
                .clone(),
            reason: "Only selected partitions were collected".into(),
        };
        let result = profile_partitions(
            &source.metadata.partition_columns,
            &inventory,
            NonZeroU64::new(100).unwrap(),
        )
        .unwrap();
        assert!(
            matches!(&result, Metadata::Partial { reason, .. } if reason.contains("Only selected partitions were collected"))
        );
        assert_eq!(
            result.collected_value().unwrap().observed_file_count,
            rows.len() as u64
        );
    }
}
