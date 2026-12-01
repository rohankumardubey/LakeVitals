use std::collections::BTreeMap;
use std::num::NonZeroU64;

use lakevitals::checks::ratio::Ratio;
use lakevitals::checks::small_files::{RatioTrigger, SmallFilePolicy};
use lakevitals::model::*;

pub fn unavailable<T>(reason: UnavailableReason) -> Metadata<T> {
    Metadata::Unavailable(UnavailableMetadata {
        reason,
        detail: "Synthetic metadata is unavailable".into(),
    })
}

pub fn snapshot(sizes: &[u64]) -> NormalizedSnapshot {
    let files = sizes
        .iter()
        .enumerate()
        .map(|(index, size)| ActiveFile {
            path: format!("file-{index}.parquet"),
            size_bytes: Metadata::Complete(*size),
            partition_values: Metadata::Complete(BTreeMap::new()),
            physical_record_count: unavailable(UnavailableReason::Missing),
        })
        .collect();
    with_inventory(Metadata::Complete(files))
}

pub fn with_inventory(inventory: Metadata<Vec<ActiveFile>>) -> NormalizedSnapshot {
    NormalizedSnapshot::new(
        SnapshotIdentity {
            table: TableIdentity {
                id: "synthetic.sizes".into(),
                format: TableFormat::Delta,
                location: None,
            },
            revision: "7".into(),
            collected_at: UnixMillis(5_000),
            adapter: AdapterIdentity {
                name: "synthetic".into(),
                version: "1".into(),
            },
        },
        TableMetadata {
            schema: unavailable(UnavailableReason::NotCollected),
            partition_columns: unavailable(UnavailableReason::NotCollected),
            active_files: inventory,
            last_commit: unavailable(UnavailableReason::Missing),
        },
    )
}

pub fn ratio(numerator: u64, denominator: u64) -> Ratio {
    Ratio::new(numerator, NonZeroU64::new(denominator).unwrap())
}

pub fn policy(cutoff: u64, minimum_count: u64, trigger: RatioTrigger) -> SmallFilePolicy {
    SmallFilePolicy::new(
        "synthetic-policy",
        NonZeroU64::new(cutoff).unwrap(),
        NonZeroU64::new(minimum_count).unwrap(),
        trigger,
        Severity::Warning,
    )
    .unwrap()
}
