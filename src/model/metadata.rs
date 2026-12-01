use std::collections::BTreeMap;

use super::{MODEL_VERSION, Metadata, UnixMillis};

/// Format identity does not imply that a reader for that format is implemented.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableFormat {
    Delta,
    Iceberg,
    Other(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableIdentity {
    /// Adapter-provided identity, stable across scans within that source.
    pub id: String,
    pub format: TableFormat,
    /// May be omitted or redacted when a location would expose private details.
    pub location: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdapterIdentity {
    pub name: String,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotIdentity {
    pub table: TableIdentity,
    /// Opaque source revision: for example a Delta version or Iceberg snapshot ID.
    /// Compare it only within the same source, table and format.
    pub revision: String,
    pub collected_at: UnixMillis,
    pub adapter: AdapterIdentity,
}

/// Logical types preserve nested schema structure for later schema comparisons.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DataType {
    Boolean,
    Int8,
    Int16,
    Int32,
    Int64,
    Float32,
    Float64,
    Decimal {
        precision: u32,
        scale: i32,
    },
    Utf8,
    Binary,
    Date,
    Timestamp {
        /// None means timezone-free, not an unknown timezone.
        timezone: Option<String>,
    },
    Struct(Vec<SchemaField>),
    List {
        element: Box<DataType>,
        element_nullable: bool,
    },
    Map {
        key: Box<DataType>,
        value: Box<DataType>,
        value_nullable: bool,
    },
    /// Preserve a source type without pretending its semantics were normalized.
    Unsupported(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchemaField {
    pub name: String,
    pub data_type: DataType,
    pub nullable: bool,
}

/// None denotes a known SQL null partition value. An absent key is not a null.
pub type PartitionValues = BTreeMap<String, Option<String>>;

/// An active file in the source snapshot, not an arbitrary storage listing entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveFile {
    pub path: String,
    pub size_bytes: Metadata<u64>,
    pub partition_values: Metadata<PartitionValues>,
    /// Physical records reported by source statistics, not necessarily live rows
    /// after features such as deletion vectors. Missing statistics are not zero.
    pub physical_record_count: Metadata<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitTimestamp {
    pub timestamp: UnixMillis,
    /// Identifies the source field used; do not silently substitute file mtime.
    pub provenance: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableMetadata {
    pub schema: Metadata<Vec<SchemaField>>,
    /// Complete empty columns mean the table is unpartitioned. These are identity
    /// partitions for the local Delta POC; transformed specs need a later extension.
    pub partition_columns: Metadata<Vec<String>>,
    /// Partial refers to a known subset of the active file inventory.
    pub active_files: Metadata<Vec<ActiveFile>>,
    /// Commit recency is distinct from freshness of business/event timestamps.
    pub last_commit: Metadata<CommitTimestamp>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedSnapshot {
    model_version: u32,
    pub identity: SnapshotIdentity,
    pub metadata: TableMetadata,
}

impl NormalizedSnapshot {
    /// The adapter must supply one consistent source revision for all fields.
    /// The model does not read storage or verify source protocol compatibility.
    pub fn new(identity: SnapshotIdentity, metadata: TableMetadata) -> Self {
        Self {
            model_version: MODEL_VERSION,
            identity,
            metadata,
        }
    }

    pub fn model_version(&self) -> u32 {
        self.model_version
    }
}
