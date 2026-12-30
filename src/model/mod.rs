//! Source-independent metadata and assessment contracts.

mod assessment;
mod diagnostic_error;
mod metadata;

pub use assessment::*;
pub use diagnostic_error::*;
pub use metadata::*;

/// Version of the in-memory contracts, independent of the package version.
///
/// A future serialized report will have its own explicit schema and version.
pub const MODEL_VERSION: u32 = 2;

/// An instant expressed in milliseconds since the Unix epoch, in UTC.
///
/// Negative values represent instants before the epoch. Assessment times are
/// provided by callers rather than read from the system clock by the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct UnixMillis(pub i64);

/// Why an adapter could not provide a metadata item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnavailableReason {
    NotCollected,
    Missing,
    Unsupported,
    Inaccessible,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnavailableMetadata {
    pub reason: UnavailableReason,
    pub detail: String,
}

/// Evidence completeness is independent of diagnostic severity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Coverage {
    Complete,
    Partial,
    Unavailable,
}

/// Known empty values and zeroes must use `Complete`, not `Unavailable`.
///
/// A partial value describes only the collected subset. Its reason must explain
/// the missing scope; consumers must not silently treat it as the full value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Metadata<T> {
    Complete(T),
    Partial { value: T, reason: String },
    Unavailable(UnavailableMetadata),
}

impl<T> Metadata<T> {
    pub fn coverage(&self) -> Coverage {
        match self {
            Self::Complete(_) => Coverage::Complete,
            Self::Partial { .. } => Coverage::Partial,
            Self::Unavailable(_) => Coverage::Unavailable,
        }
    }

    /// Returns a value only when the entire declared scope was collected.
    pub fn complete_value(&self) -> Option<&T> {
        match self {
            Self::Complete(value) => Some(value),
            Self::Partial { .. } | Self::Unavailable(_) => None,
        }
    }

    /// Returns collected evidence, which may represent only a partial scope.
    pub fn collected_value(&self) -> Option<&T> {
        match self {
            Self::Complete(value) | Self::Partial { value, .. } => Some(value),
            Self::Unavailable(_) => None,
        }
    }
}
