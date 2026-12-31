use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use lakevitals::{
    model::{NormalizedSnapshot, SnapshotIdentity, UnixMillis},
    report::{ReportRevision, SourceErrorCode},
    sources::delta::LocalDeltaReader,
};

pub fn collection_time() -> Result<UnixMillis, &'static str> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| i64::try_from(duration.as_millis()).ok())
        .map(UnixMillis)
        .ok_or("The system clock cannot provide a supported collection timestamp")
}

pub fn read_local_snapshot(
    path: &Path,
    collected_at: UnixMillis,
) -> Result<NormalizedSnapshot, &'static str> {
    LocalDeltaReader::new()
        .read_snapshot(path, collected_at)
        .map_err(|error| SourceErrorCode::from(error.kind).message())
}

pub fn print_revision(identity: &SnapshotIdentity) {
    let revision = ReportRevision::from(identity);
    println!(
        "Local Delta version: {}",
        revision.revision.as_deref().unwrap_or("withheld")
    );
}
