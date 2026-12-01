use std::num::NonZeroU64;

use crate::model::MetricValue;

/// An exact fraction with a positive denominator. Construction preserves the
/// original counts; equality compares those counts, not reduced fractions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ratio {
    numerator: u64,
    denominator: NonZeroU64,
}

impl Ratio {
    pub const fn new(numerator: u64, denominator: NonZeroU64) -> Self {
        Self {
            numerator,
            denominator,
        }
    }

    pub fn numerator(self) -> u64 {
        self.numerator
    }

    pub fn denominator(self) -> NonZeroU64 {
        self.denominator
    }

    /// Inclusive comparison using u128 products, including values near u64::MAX.
    pub fn is_at_least(self, minimum: Self) -> bool {
        u128::from(self.numerator) * u128::from(minimum.denominator.get())
            >= u128::from(minimum.numerator) * u128::from(self.denominator.get())
    }

    /// Canonical form for policy identity; does not change observation counts.
    pub fn reduced(self) -> (u64, u64) {
        let (mut left, mut right) = (self.numerator, self.denominator.get());
        while right != 0 {
            (left, right) = (right, left % right);
        }
        (self.numerator / left, self.denominator.get() / left)
    }
}

impl From<Ratio> for MetricValue {
    fn from(ratio: Ratio) -> Self {
        Self::Ratio {
            numerator: ratio.numerator,
            denominator: ratio.denominator,
        }
    }
}
