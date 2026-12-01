use std::collections::BTreeMap;

use delta_kernel::arrow::array::{
    Array, Int64Array, LargeStringArray, MapArray, StringArray, StringViewArray, StructArray,
};
use delta_kernel::engine::arrow_data::ArrowEngineData;
use delta_kernel::scan::ScanMetadata;

use crate::model::{
    ActiveFile, Metadata, PartitionValues, ScanError, ScanErrorKind, UnavailableMetadata,
    UnavailableReason,
};

use super::error::failure;

pub(super) fn collect_files(
    metadata: &ScanMetadata,
    partition_columns: &[String],
    files: &mut Vec<ActiveFile>,
) -> Result<(), ScanError> {
    let data = metadata
        .scan_files
        .data()
        .any_ref()
        .downcast_ref::<ArrowEngineData>()
        .ok_or_else(|| failure(ScanErrorKind::Io))?;
    let batch = data.record_batch();
    let column = |name| {
        batch
            .column_by_name(name)
            .map(|array| array.as_ref())
            .ok_or_else(|| failure(ScanErrorKind::Io))
    };
    let paths = column("path")?;
    let sizes = column("size")?
        .as_any()
        .downcast_ref::<Int64Array>()
        .ok_or_else(|| failure(ScanErrorKind::Io))?;
    let stats = column("stats")?;
    let constants = column("fileConstantValues")?
        .as_any()
        .downcast_ref::<StructArray>()
        .ok_or_else(|| failure(ScanErrorKind::Io))?;
    let partitions = constants
        .column_by_name("partitionValues")
        .and_then(|array| array.as_any().downcast_ref::<MapArray>())
        .ok_or_else(|| failure(ScanErrorKind::Io))?;
    let deletion_vectors = column("deletionVector")?;
    for row in 0..batch.num_rows() {
        // Kernel defines an omitted selection-vector tail as selected, not false.
        if !metadata
            .scan_files
            .selection_vector()
            .get(row)
            .copied()
            .unwrap_or(true)
        {
            continue;
        }
        if deletion_vectors.is_valid(row) {
            return Err(failure(ScanErrorKind::UnsupportedFeature));
        }
        let path = string_value(paths, row)?
            .ok_or_else(|| failure(ScanErrorKind::InvalidTable))?
            .to_owned();
        if sizes.is_null(row) {
            return Err(failure(ScanErrorKind::InvalidTable));
        }
        let size =
            u64::try_from(sizes.value(row)).map_err(|_| failure(ScanErrorKind::InvalidTable))?;
        files.push(ActiveFile {
            path,
            size_bytes: Metadata::Complete(size),
            partition_values: Metadata::Complete(partition_values(
                partitions,
                row,
                constants.is_null(row),
                partition_columns,
            )?),
            physical_record_count: record_count(string_value(stats, row)?),
        });
    }
    Ok(())
}

fn string_value(array: &dyn Array, row: usize) -> Result<Option<&str>, ScanError> {
    if array.is_null(row) {
        return Ok(None);
    }
    if let Some(array) = array.as_any().downcast_ref::<StringArray>() {
        return Ok(Some(array.value(row)));
    }
    if let Some(array) = array.as_any().downcast_ref::<LargeStringArray>() {
        return Ok(Some(array.value(row)));
    }
    if let Some(array) = array.as_any().downcast_ref::<StringViewArray>() {
        return Ok(Some(array.value(row)));
    }
    Err(failure(ScanErrorKind::Io))
}

fn partition_values(
    partitions: &MapArray,
    row: usize,
    parent_is_null: bool,
    columns: &[String],
) -> Result<PartitionValues, ScanError> {
    let mut values = BTreeMap::new();
    if !parent_is_null && partitions.is_valid(row) {
        let entries = partitions.value(row);
        for index in 0..entries.len() {
            let key = string_value(entries.column(0).as_ref(), index)?
                .ok_or_else(|| failure(ScanErrorKind::InvalidTable))?;
            let value = string_value(entries.column(1).as_ref(), index)?.map(str::to_owned);
            if values.insert(key.to_owned(), value).is_some() {
                return Err(failure(ScanErrorKind::InvalidTable));
            }
        }
    }
    // Null values are explicit None entries. Missing keys are malformed metadata,
    // not null values. Kernel's convenience ScanFile map drops null entries, so
    // this adapter deliberately reads the nullable Arrow map instead.
    if values.len() != columns.len() || columns.iter().any(|name| !values.contains_key(name)) {
        return Err(failure(ScanErrorKind::InvalidTable));
    }
    Ok(values)
}

fn record_count(stats: Option<&str>) -> Metadata<u64> {
    let count = stats
        .and_then(|json| serde_json::from_str::<serde_json::Value>(json).ok())
        .and_then(|value| value.get("numRecords").and_then(|value| value.as_u64()));
    match count {
        Some(count) => Metadata::Complete(count),
        None => Metadata::Unavailable(UnavailableMetadata {
            reason: UnavailableReason::Missing,
            detail: "No usable physical numRecords statistic was recorded for this file".into(),
        }),
    }
}
