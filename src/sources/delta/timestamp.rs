use std::fs::File;
use std::io::{BufRead, BufReader, ErrorKind};
use std::path::Path;

use crate::model::{
    CommitTimestamp, Metadata, ScanError, ScanErrorKind, UnavailableMetadata, UnavailableReason,
    UnixMillis,
};

use super::error::{failure, from_io};

pub(super) fn read_commit_timestamp(
    table_path: &Path,
    version: u64,
) -> Result<Metadata<CommitTimestamp>, ScanError> {
    // Read only the commit selected by Kernel. This does not reconstruct table
    // state, scan history, or use file modification times as commit timestamps.
    let path = table_path
        .join("_delta_log")
        .join(format!("{version:020}.json"));
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return Ok(unavailable(
                UnavailableReason::Missing,
                "The snapshot commit JSON is not retained; a checkpoint cannot supply commitInfo",
            ));
        }
        Err(error) if error.kind() == ErrorKind::PermissionDenied => {
            return Ok(unavailable(
                UnavailableReason::Inaccessible,
                "The snapshot commit timestamp could not be accessed",
            ));
        }
        Err(error) => return Err(from_io(error)),
    };
    let mut commit = None;
    for line in BufReader::new(file).lines() {
        let line = line.map_err(from_io)?;
        let value: serde_json::Value =
            serde_json::from_str(&line).map_err(|_| failure(ScanErrorKind::InvalidTable))?;
        if let Some(info) = value.get("commitInfo").filter(|info| !info.is_null()) {
            if commit.is_some() {
                return Err(failure(ScanErrorKind::InvalidTable));
            }
            commit = Some(info.clone());
        }
    }
    if let Some(info) = commit {
        let field = if info
            .get("inCommitTimestamp")
            .is_some_and(|value| !value.is_null())
        {
            "inCommitTimestamp"
        } else {
            "timestamp"
        };
        if let Some(timestamp) = info.get(field).and_then(|value| value.as_i64()) {
            return Ok(Metadata::Complete(CommitTimestamp {
                timestamp: UnixMillis(timestamp),
                provenance: format!("_delta_log/{version:020}.json:commitInfo.{field}"),
            }));
        }
    }
    Ok(unavailable(
        UnavailableReason::Missing,
        "The snapshot commit does not contain a usable commit timestamp",
    ))
}

fn unavailable(reason: UnavailableReason, detail: &str) -> Metadata<CommitTimestamp> {
    Metadata::Unavailable(UnavailableMetadata {
        reason,
        detail: detail.into(),
    })
}
