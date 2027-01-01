//! Internal building blocks for read-only lakehouse assessments.
//!
//! The versioned JSON contract lives in `report`, independently of the internal model.

pub mod checks;
pub mod config;
pub mod diagnostics;
mod disclosure;
pub mod history;
pub mod model;
pub mod publication;
pub mod report;
pub mod sources;
pub mod summary;
