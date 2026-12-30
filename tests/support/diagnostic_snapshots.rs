use lakevitals::model::{CommitTimestamp, Metadata, NormalizedSnapshot, UnixMillis};

/// One active file per synthetic region.
pub fn snapshot(id: &str, sizes: &[u64], committed_at: i64) -> NormalizedSnapshot {
    let rows = sizes
        .iter()
        .copied()
        .enumerate()
        .map(|(index, size)| (index.to_string(), size));
    with_partitions(id, rows, committed_at)
}

/// Supply grouping and byte sizes independently of paths, plus a fixed commit instant.
pub fn with_partitions<K: Into<String>>(
    id: &str,
    rows: impl IntoIterator<Item = (K, u64)>,
    committed_at: i64,
) -> NormalizedSnapshot {
    let (keys, sizes): (Vec<_>, Vec<_>) = rows.into_iter().unzip();
    let mut snapshot = super::metadata::snapshot(&sizes);
    snapshot.identity.table.id = id.into();
    snapshot.metadata.last_commit = Metadata::Complete(CommitTimestamp {
        timestamp: UnixMillis(committed_at),
        provenance: "synthetic commit timestamp".into(),
    });
    snapshot.metadata.partition_columns = Metadata::Complete(vec!["region".into()]);
    if let Metadata::Complete(files) = &mut snapshot.metadata.active_files {
        for (file, key) in files.iter_mut().zip(keys) {
            file.partition_values =
                Metadata::Complete([("region".into(), Some(key.into()))].into());
        }
    }
    snapshot
}
