//! Durable local assessments and evidence-based comparisons.

mod compare;
mod finding;
mod scope;
mod store;

pub use compare::{
    CheckComparison, Comparison, ComparisonError, ComparisonLimit, RunSide, TableComparison,
    compare,
};
pub use finding::{FindingChange, FindingKind, FindingObservation, FindingStatus, MeasuredValue};
pub use scope::ScopeError;
pub use store::{
    HISTORY_VERSION, HistoryError, HistoryStore, PreparedRun, RunId, SavedRun, StagedRun,
};
