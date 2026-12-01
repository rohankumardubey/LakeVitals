use std::fs;
use std::path::Path;
use std::sync::Arc;

use delta_kernel::Snapshot;
use delta_kernel::object_store::local::LocalFileSystem;
use delta_kernel_default_engine::DefaultEngineBuilder;
use delta_kernel_default_engine::executor::tokio::TokioMultiThreadExecutor;
use serde_json::{Value, json};
use tempfile::TempDir;
use url::Url;

/// Synthetic log-only fixture. Data files intentionally do not exist: a metadata
/// inventory must not open them or require them to exist on storage.
pub struct DeltaFixture {
    directory: TempDir,
}

impl DeltaFixture {
    pub fn new(partition_columns: &[&str]) -> Self {
        Self::with_writer_version(partition_columns, 2)
    }

    pub fn with_writer_version(partition_columns: &[&str], writer_version: u32) -> Self {
        let fixture = Self {
            directory: tempfile::tempdir().unwrap(),
        };
        fs::create_dir(fixture.path().join("_delta_log")).unwrap();
        fixture.write_commit(
            0,
            &[
                json!({"protocol": {"minReaderVersion": 1, "minWriterVersion": writer_version}}),
                json!({"metaData": {
                    "id": "synthetic-table-id",
                    "format": {"provider": "parquet", "options": {}},
                    "schemaString": schema().to_string(),
                    "partitionColumns": partition_columns,
                    "configuration": {},
                    "createdTime": 100
                }}),
                json!({"commitInfo": {"timestamp": 100}}),
            ],
        );
        fixture
    }

    pub fn path(&self) -> &Path {
        self.directory.path()
    }

    pub fn write_commit(&self, version: u64, actions: &[Value]) {
        let contents: String = actions.iter().map(|action| format!("{action}\n")).collect();
        fs::write(
            self.path()
                .join("_delta_log")
                .join(format!("{version:020}.json")),
            contents,
        )
        .unwrap();
    }

    pub fn checkpoint(&self) {
        // Writes are restricted to fixture setup. Production code never calls
        // Kernel checkpoint/transaction/write APIs.
        let executor = TokioMultiThreadExecutor::new_owned_runtime(Some(2), None).unwrap();
        let engine = DefaultEngineBuilder::new(Arc::new(LocalFileSystem::new()))
            .with_task_executor(Arc::new(executor))
            .build();
        let snapshot = Snapshot::builder_for(Url::from_directory_path(self.path()).unwrap())
            .build(&engine)
            .unwrap();
        snapshot.checkpoint(&engine, None).unwrap();
    }
}

pub fn add(path: &str, size: i64, partitions: Value, count: Option<u64>) -> Value {
    let mut add = json!({
        "path": path,
        "size": size,
        "partitionValues": partitions,
        "modificationTime": 999_999,
        "dataChange": true
    });
    if let Some(count) = count {
        add["stats"] = Value::String(json!({"numRecords": count}).to_string());
    }
    json!({"add": add})
}

fn schema() -> Value {
    json!({"type": "struct", "fields": [
        {"name": "id", "type": "long", "nullable": false, "metadata": {}},
        {"name": "region", "type": "string", "nullable": true, "metadata": {}},
        {"name": "items", "type": {
            "type": "array", "containsNull": true, "elementType": {
                "type": "struct", "fields": [
                    {"name": "amount", "type": "decimal(18,2)", "nullable": false, "metadata": {}},
                    {"name": "tags", "type": {"type": "map", "keyType": "string", "valueType": "string", "valueContainsNull": true}, "nullable": true, "metadata": {}}
                ]
            }
        }, "nullable": false, "metadata": {}},
        {"name": "created_at", "type": "timestamp", "nullable": true, "metadata": {}}
    ]})
}
