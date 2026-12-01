use delta_kernel::schema::{DataType as KernelType, PrimitiveType, StructType};

use crate::model::{DataType, SchemaField};

pub(super) fn normalize_schema(schema: &StructType) -> Vec<SchemaField> {
    schema
        .fields()
        .map(|field| SchemaField {
            name: field.name().to_owned(),
            data_type: normalize_type(field.data_type()),
            nullable: field.is_nullable(),
        })
        .collect()
}

fn normalize_type(data_type: &KernelType) -> DataType {
    match data_type {
        KernelType::Primitive(primitive) => match primitive {
            PrimitiveType::Boolean => DataType::Boolean,
            PrimitiveType::Byte => DataType::Int8,
            PrimitiveType::Short => DataType::Int16,
            PrimitiveType::Integer => DataType::Int32,
            PrimitiveType::Long => DataType::Int64,
            PrimitiveType::Float => DataType::Float32,
            PrimitiveType::Double => DataType::Float64,
            PrimitiveType::String => DataType::Utf8,
            PrimitiveType::Binary => DataType::Binary,
            PrimitiveType::Date => DataType::Date,
            PrimitiveType::Timestamp => DataType::Timestamp {
                timezone: Some("UTC".into()),
            },
            PrimitiveType::TimestampNtz => DataType::Timestamp { timezone: None },
            PrimitiveType::Decimal(decimal) => DataType::Decimal {
                precision: decimal.precision().into(),
                scale: decimal.scale().into(),
            },
            _ => DataType::Unsupported(data_type.to_string()),
        },
        KernelType::Struct(schema) => DataType::Struct(normalize_schema(schema)),
        KernelType::Array(array) => DataType::List {
            element: Box::new(normalize_type(array.element_type())),
            element_nullable: array.contains_null(),
        },
        KernelType::Map(map) => DataType::Map {
            key: Box::new(normalize_type(map.key_type())),
            value: Box::new(normalize_type(map.value_type())),
            value_nullable: map.value_contains_null(),
        },
        _ => DataType::Unsupported(data_type.to_string()),
    }
}
