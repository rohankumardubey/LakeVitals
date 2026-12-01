use std::error::Error;
use std::fmt;
use std::num::NonZeroU64;

use crate::model::{CheckContext, PolicyReference, Severity};

use super::super::ratio::Ratio;
use super::{RULE_ID, RULE_VERSION};

/// A policy selects one decision basis. Both shares are still measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RatioTrigger {
    CountShare(Ratio),
    ByteShare(Ratio),
}

impl RatioTrigger {
    pub fn minimum(self) -> Ratio {
        match self {
            Self::CountShare(ratio) | Self::ByteShare(ratio) => ratio,
        }
    }

    pub fn metric(self) -> &'static str {
        match self {
            Self::CountShare(_) => "small_file_count_share",
            Self::ByteShare(_) => "small_file_byte_share",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolicyError {
    EmptyId,
    ShareAboveOne,
}

impl fmt::Display for PolicyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::EmptyId => "A small-file policy needs a nonempty ID",
            Self::ShareAboveOne => "A minimum small-file share must lie between zero and one",
        })
    }
}

impl Error for PolicyError {}

/// No default cutoff or trigger is prescribed. A finding requires both at least
/// `minimum_small_files` and a selected share greater than or equal to its minimum.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmallFilePolicy {
    id: String,
    cutoff_bytes: NonZeroU64,
    minimum_small_files: NonZeroU64,
    trigger: RatioTrigger,
    severity: Severity,
}

impl SmallFilePolicy {
    pub fn new(
        id: impl Into<String>,
        cutoff_bytes: NonZeroU64,
        minimum_small_files: NonZeroU64,
        trigger: RatioTrigger,
        severity: Severity,
    ) -> Result<Self, PolicyError> {
        let id = id.into().trim().to_owned();
        if id.is_empty() {
            return Err(PolicyError::EmptyId);
        }
        if trigger.minimum().numerator() > trigger.minimum().denominator().get() {
            return Err(PolicyError::ShareAboveOne);
        }
        Ok(Self {
            id,
            cutoff_bytes,
            minimum_small_files,
            trigger,
            severity,
        })
    }

    pub fn cutoff_bytes(&self) -> NonZeroU64 {
        self.cutoff_bytes
    }
    pub fn minimum_small_files(&self) -> NonZeroU64 {
        self.minimum_small_files
    }
    pub fn trigger(&self) -> RatioTrigger {
        self.trigger
    }
    pub fn severity(&self) -> Severity {
        self.severity
    }

    pub fn context(&self) -> CheckContext {
        let (numerator, denominator) = self.trigger.minimum().reduced();
        CheckContext {
            rule_id: RULE_ID.into(),
            rule_version: RULE_VERSION.into(),
            policy: PolicyReference {
                id: self.id.clone(),
                revision: format!(
                    "small-files/v1;cutoff={};min-count={};basis={};share={numerator}/{denominator};severity={:?}",
                    self.cutoff_bytes,
                    self.minimum_small_files,
                    self.trigger.metric(),
                    self.severity
                ),
            },
        }
    }
}
