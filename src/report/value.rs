use std::{fmt, str::FromStr};

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

use crate::model::{Metadata, UnavailableMetadata, UnavailableReason};

/// A canonical decimal JSON string for measurements that require exact integers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Integer<T>(pub T);

impl<T: fmt::Display> Serialize for Integer<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(&self.0)
    }
}

impl<'de, T: FromStr + fmt::Display> Deserialize<'de> for Integer<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let value: T = text
            .parse()
            .map_err(|_| de::Error::custom("integer out of range or invalid"))?;
        if value.to_string() != text {
            return Err(de::Error::custom("noncanonical decimal integer"));
        }
        Ok(Self(value))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
pub enum ReportMetadata<T> {
    Complete { value: T },
    Partial { value: T, reason: ReportReason },
    Unavailable { reason: ReportUnavailable },
}

impl<T> ReportMetadata<T> {
    pub(super) fn project<'a, U>(value: &'a Metadata<U>, project: impl FnOnce(&'a U) -> T) -> Self {
        match value {
            Metadata::Complete(value) => Self::Complete {
                value: project(value),
            },
            Metadata::Partial { value, reason } => Self::Partial {
                value: project(value),
                reason: ReportReason::from_detail(reason),
            },
            Metadata::Unavailable(unavailable) => Self::Unavailable {
                reason: unavailable.into(),
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReportUnavailable {
    pub code: UnavailableCode,
    pub detail: ReportReason,
}

impl From<&UnavailableMetadata> for ReportUnavailable {
    fn from(value: &UnavailableMetadata) -> Self {
        let code = match value.reason {
            UnavailableReason::NotCollected => UnavailableCode::NotCollected,
            UnavailableReason::Missing => UnavailableCode::Missing,
            UnavailableReason::Unsupported => UnavailableCode::Unsupported,
            UnavailableReason::Inaccessible => UnavailableCode::Inaccessible,
        };
        Self {
            code,
            detail: ReportReason::from_detail(&value.detail),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnavailableCode {
    NotCollected,
    Missing,
    Unsupported,
    Inaccessible,
}

/// Known safe explanations have stable codes. Arbitrary adapter text is omitted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReportReason {
    Unpartitioned,
    CadenceNotConfigured,
    NoCompleteCommitTimestamp,
    InsufficientPartitions,
    NoMeasuredBytes,
    IncompleteFileSizes,
    IncompletePartitionLayout,
    Redacted,
}

impl ReportReason {
    pub(super) fn from_detail(detail: &str) -> Self {
        match detail {
            "Partition-layout checks do not apply to an unpartitioned table" => Self::Unpartitioned,
            "No expected update cadence is configured for this table" => Self::CadenceNotConfigured,
            "The snapshot commit JSON is not retained; a checkpoint cannot supply commitInfo"
            | "The snapshot commit does not contain a usable commit timestamp" => {
                Self::NoCompleteCommitTimestamp
            }
            // These are prefixes and fixed fragments emitted by the built-in rules.
            // The input itself is never returned, including after a known prefix.
            value
                if value.starts_with("A complete commit timestamp is required to measure age.") =>
            {
                Self::NoCompleteCommitTimestamp
            }
            value
                if value.contains(" observed partitions are below the configured minimum of ") =>
            {
                Self::InsufficientPartitions
            }
            value
                if value.starts_with("The configured byte-share ")
                    && value.ends_with(" measured bytes are zero") =>
            {
                Self::NoMeasuredBytes
            }
            value if value.contains(" observed files have complete sizes.") => {
                Self::IncompleteFileSizes
            }
            value if value.contains(" observed files have complete partition keys;") => {
                Self::IncompletePartitionLayout
            }
            _ => Self::Redacted,
        }
    }
}
