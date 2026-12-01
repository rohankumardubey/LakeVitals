use std::num::NonZeroU64;

use lakevitals::checks::recency::RecencyPolicy;
use lakevitals::model::{CommitTimestamp, Metadata, NormalizedSnapshot, Severity, UnixMillis};

pub fn policy(cadence: Option<u64>, grace: u64) -> RecencyPolicy {
    RecencyPolicy::new(
        "synthetic-recency",
        cadence.map(|value| NonZeroU64::new(value).unwrap()),
        grace,
        Severity::Warning,
    )
    .unwrap()
}

pub fn snapshot(committed_at: i64) -> NormalizedSnapshot {
    let mut snapshot = super::metadata::snapshot(&[]);
    snapshot.metadata.last_commit = Metadata::Complete(CommitTimestamp {
        timestamp: UnixMillis(committed_at),
        provenance: "Synthetic snapshot revision 7 commitInfo.timestamp".into(),
    });
    snapshot
}
