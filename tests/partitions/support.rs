use std::num::NonZeroU64;

use lakevitals::checks::partitions::{ImbalanceTrigger, PartitionPolicy};
use lakevitals::checks::ratio::Ratio;
use lakevitals::model::{Metadata, NormalizedSnapshot, Severity};

pub fn ratio(numerator: u64, denominator: u64) -> Ratio {
    Ratio::new(numerator, NonZeroU64::new(denominator).unwrap())
}

pub fn policy(
    cutoff: u64,
    tiny_share: Ratio,
    minimum: u64,
    imbalance: ImbalanceTrigger,
) -> PartitionPolicy {
    PartitionPolicy::new(
        "synthetic-partitions",
        NonZeroU64::new(cutoff).unwrap(),
        tiny_share,
        NonZeroU64::new(minimum).unwrap(),
        imbalance,
        Severity::Warning,
    )
    .unwrap()
}

pub fn snapshot(rows: &[(&str, u64)]) -> NormalizedSnapshot {
    let keys: Vec<_> = rows
        .iter()
        .map(|(key, size)| ([Some(*key)], *size))
        .collect();
    let rows: Vec<_> = keys
        .iter()
        .map(|(key, size)| (key.as_slice(), *size))
        .collect();
    with_keys(&["region"], &rows)
}

pub fn with_keys(columns: &[&str], rows: &[(&[Option<&str>], u64)]) -> NormalizedSnapshot {
    let sizes: Vec<_> = rows.iter().map(|(_, size)| *size).collect();
    let mut snapshot = super::metadata::snapshot(&sizes);
    snapshot.metadata.partition_columns =
        Metadata::Complete(columns.iter().map(|column| (*column).into()).collect());
    if let Metadata::Complete(files) = &mut snapshot.metadata.active_files {
        for (file, (values, _)) in files.iter_mut().zip(rows) {
            assert_eq!(values.len(), columns.len());
            file.partition_values = Metadata::Complete(
                columns
                    .iter()
                    .zip(*values)
                    .map(|(column, value)| ((*column).into(), value.map(String::from)))
                    .collect(),
            );
        }
    }
    snapshot
}
