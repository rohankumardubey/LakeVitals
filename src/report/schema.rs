use serde::{Deserialize, Serialize};

use crate::{
    disclosure::public_label,
    model::{DataType, SchemaField},
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReportField {
    pub name: Option<String>,
    pub nullable: bool,
    pub data_type: ReportType,
}

impl From<&SchemaField> for ReportField {
    fn from(value: &SchemaField) -> Self {
        Self {
            name: public_label(&value.name),
            nullable: value.nullable,
            data_type: (&value.data_type).into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ReportType {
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
        timezone: Timezone,
    },
    Struct {
        fields: Vec<ReportField>,
    },
    List {
        element: Box<ReportType>,
        element_nullable: bool,
    },
    Map {
        key: Box<ReportType>,
        value: Box<ReportType>,
        value_nullable: bool,
    },
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Timezone {
    Naive,
    Named { name: String },
    Redacted,
}

impl From<&DataType> for ReportType {
    fn from(value: &DataType) -> Self {
        match value {
            DataType::Boolean => Self::Boolean,
            DataType::Int8 => Self::Int8,
            DataType::Int16 => Self::Int16,
            DataType::Int32 => Self::Int32,
            DataType::Int64 => Self::Int64,
            DataType::Float32 => Self::Float32,
            DataType::Float64 => Self::Float64,
            DataType::Decimal { precision, scale } => Self::Decimal {
                precision: *precision,
                scale: *scale,
            },
            DataType::Utf8 => Self::Utf8,
            DataType::Binary => Self::Binary,
            DataType::Date => Self::Date,
            DataType::Timestamp { timezone } => Self::Timestamp {
                timezone: match timezone {
                    None => Timezone::Naive,
                    Some(value) => public_label(value)
                        .map_or(Timezone::Redacted, |name| Timezone::Named { name }),
                },
            },
            DataType::Struct(fields) => Self::Struct {
                fields: fields.iter().map(Into::into).collect(),
            },
            DataType::List {
                element,
                element_nullable,
            } => Self::List {
                element: Box::new(element.as_ref().into()),
                element_nullable: *element_nullable,
            },
            DataType::Map {
                key,
                value,
                value_nullable,
            } => Self::Map {
                key: Box::new(key.as_ref().into()),
                value: Box::new(value.as_ref().into()),
                value_nullable: *value_nullable,
            },
            DataType::Unsupported(_) => Self::Unsupported,
        }
    }
}
