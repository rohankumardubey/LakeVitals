use std::num::NonZeroU64;

use lakevitals::checks::ratio::Ratio;
use lakevitals::checks::small_files::{RatioTrigger, SmallFilePolicy};
use lakevitals::model::Severity;

pub use super::metadata::{snapshot, unavailable, with_inventory};

pub fn ratio(numerator: u64, denominator: u64) -> Ratio {
    Ratio::new(numerator, NonZeroU64::new(denominator).unwrap())
}

pub fn policy(cutoff: u64, minimum_count: u64, trigger: RatioTrigger) -> SmallFilePolicy {
    SmallFilePolicy::new(
        "synthetic-policy",
        NonZeroU64::new(cutoff).unwrap(),
        NonZeroU64::new(minimum_count).unwrap(),
        trigger,
        Severity::Warning,
    )
    .unwrap()
}
