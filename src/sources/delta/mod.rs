//! Local Delta metadata reader for baseline reader-1 / writer-1-or-2 tables.
//!
//! Kernel owns log replay and checkpoint handling. No data-file reads, source
//! writes, query predicates or file-existence checks are performed by this adapter.

mod error;
mod files;
mod schema;
mod timestamp;

use std::fs;
use std::path::Path;
use std::sync::Arc;

use delta_kernel::Snapshot;
use delta_kernel::object_store::local::LocalFileSystem;
use delta_kernel_default_engine::executor::tokio::TokioBackgroundExecutor;
use delta_kernel_default_engine::{DefaultEngine, DefaultEngineBuilder};
use url::Url;

use crate::model::{
    AdapterIdentity, Metadata, NormalizedSnapshot, ScanError, ScanErrorKind, SnapshotIdentity,
    TableFormat, TableIdentity, TableMetadata, UnixMillis,
};

use self::error::{failure, from_io, from_kernel};

/// A reusable local reader with a background I/O executor owned by the instance.
///
/// This API is blocking. Async applications should call it on a blocking worker.
pub struct LocalDeltaReader {
    engine: DefaultEngine<TokioBackgroundExecutor>,
}

impl Default for LocalDeltaReader {
    fn default() -> Self {
        Self {
            engine: DefaultEngineBuilder::new(Arc::new(LocalFileSystem::new())).build(),
        }
    }
}

impl LocalDeltaReader {
    pub fn new() -> Self {
        Self::default()
    }

    /// Load the latest discoverable consistent revision at an existing local path.
    ///
    /// `collected_at` is provided by the caller, not inferred from file mtimes.
    /// Unsupported features and any failed replay return an error, never a partial
    /// inventory presented as a complete snapshot. Concurrent newer commits do not
    /// change the selected revision after Kernel has built the snapshot.
    pub fn read_snapshot(
        &self,
        table_path: &Path,
        collected_at: UnixMillis,
    ) -> Result<NormalizedSnapshot, ScanError> {
        let path = fs::canonicalize(table_path).map_err(from_io)?;
        if !fs::metadata(&path).map_err(from_io)?.is_dir() {
            return Err(failure(ScanErrorKind::InvalidTable));
        }
        match fs::metadata(path.join("_delta_log")) {
            Ok(metadata) if metadata.is_dir() => {}
            Ok(_) => return Err(failure(ScanErrorKind::InvalidTable)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(failure(ScanErrorKind::InvalidTable));
            }
            Err(error) => return Err(from_io(error)),
        }
        let table_url =
            Url::from_directory_path(&path).map_err(|_| failure(ScanErrorKind::InvalidTable))?;
        let snapshot = Snapshot::builder_for(table_url)
            .build(&self.engine)
            .map_err(from_kernel)?;
        let configuration = snapshot.table_configuration();
        let protocol = configuration.protocol();
        let metadata = configuration.metadata();
        // Expanding this boundary requires source fixtures for the added feature.
        if protocol.min_reader_version() != 1
            || !(1..=2).contains(&protocol.min_writer_version())
            || metadata
                .configuration()
                .get("delta.columnMapping.mode")
                .is_some_and(|mode| mode != "none")
            || metadata.format_provider() != "parquet"
        {
            return Err(failure(ScanErrorKind::UnsupportedFeature));
        }
        let partition_columns = metadata.partition_columns().to_vec();
        let schema = schema::normalize_schema(&snapshot.schema());
        let identity = SnapshotIdentity {
            table: TableIdentity {
                id: metadata.id().to_owned(),
                format: TableFormat::Delta,
                location: Some(snapshot.table_root().to_string()),
            },
            revision: snapshot.version().to_string(),
            collected_at,
            adapter: AdapterIdentity {
                name: "lakevitals.local-delta".into(),
                version: format!("{}+kernel.0.30.1", env!("CARGO_PKG_VERSION")),
            },
        };
        let last_commit = timestamp::read_commit_timestamp(&path, snapshot.version())?;
        // No predicate: inventory must include every active file, not just files
        // surviving data skipping for a particular query.
        let scan = snapshot.scan_builder().build().map_err(from_kernel)?;
        let mut active_files = Vec::new();
        for batch in scan.scan_metadata(&self.engine).map_err(from_kernel)? {
            files::collect_files(
                &batch.map_err(from_kernel)?,
                &partition_columns,
                &mut active_files,
            )?;
        }
        active_files.sort_unstable_by(|left, right| left.path.cmp(&right.path));
        Ok(NormalizedSnapshot::new(
            identity,
            TableMetadata {
                schema: Metadata::Complete(schema),
                partition_columns: Metadata::Complete(partition_columns),
                active_files: Metadata::Complete(active_files),
                last_commit,
            },
        ))
    }
}
