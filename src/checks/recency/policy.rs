use std::error::Error;
use std::fmt;
use std::num::NonZeroU64;

use crate::model::{CheckContext, PolicyReference, Severity};

use super::{RULE_ID, RULE_VERSION};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolicyError {
    EmptyId,
    GraceWithoutCadence,
    DeadlineOverflow,
}

impl fmt::Display for PolicyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::EmptyId => "A recency policy needs a nonempty ID",
            Self::GraceWithoutCadence => "Recency grace requires an expected cadence",
            Self::DeadlineOverflow => "Expected cadence plus grace exceeds u64 milliseconds",
        })
    }
}

impl Error for PolicyError {}

/// No default cadence is assumed. `None` intentionally leaves the check
/// unconfigured. A configured check finds an overdue update only when its age
/// exceeds cadence plus grace; equality passes. All durations use milliseconds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecencyPolicy {
    id: String,
    expected_cadence_millis: Option<NonZeroU64>,
    grace_millis: u64,
    maximum_age_millis: Option<u64>,
    severity: Severity,
}

impl RecencyPolicy {
    pub fn new(
        id: impl Into<String>,
        expected_cadence_millis: Option<NonZeroU64>,
        grace_millis: u64,
        severity: Severity,
    ) -> Result<Self, PolicyError> {
        let id = id.into().trim().to_owned();
        if id.is_empty() {
            return Err(PolicyError::EmptyId);
        }
        let maximum_age_millis = match expected_cadence_millis {
            Some(cadence) => Some(
                cadence
                    .get()
                    .checked_add(grace_millis)
                    .ok_or(PolicyError::DeadlineOverflow)?,
            ),
            None if grace_millis != 0 => return Err(PolicyError::GraceWithoutCadence),
            None => None,
        };
        Ok(Self {
            id,
            expected_cadence_millis,
            grace_millis,
            maximum_age_millis,
            severity,
        })
    }

    pub fn expected_cadence_millis(&self) -> Option<NonZeroU64> {
        self.expected_cadence_millis
    }

    pub fn grace_millis(&self) -> u64 {
        self.grace_millis
    }

    pub fn maximum_age_millis(&self) -> Option<u64> {
        self.maximum_age_millis
    }

    pub fn severity(&self) -> Severity {
        self.severity
    }

    pub fn context(&self) -> CheckContext {
        let cadence = match self.expected_cadence_millis {
            Some(value) => value.to_string(),
            None => "none".into(),
        };
        CheckContext {
            rule_id: RULE_ID.into(),
            rule_version: RULE_VERSION.into(),
            policy: PolicyReference {
                id: self.id.clone(),
                revision: format!(
                    "recency/v1;cadence-ms={cadence};grace-ms={};severity={:?}",
                    self.grace_millis, self.severity
                ),
            },
        }
    }
}
