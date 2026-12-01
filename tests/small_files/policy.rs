use std::num::NonZeroU64;

use lakevitals::checks::small_files::{PolicyError, RatioTrigger, SmallFilePolicy};
use lakevitals::model::Severity;

use super::snapshots::{policy, ratio};

#[test]
fn invalid_policy_identity_and_out_of_range_shares_are_rejected() {
    let one = NonZeroU64::new(1).unwrap();
    assert_eq!(
        SmallFilePolicy::new(
            " \n ",
            one,
            one,
            RatioTrigger::CountShare(ratio(1, 2)),
            Severity::Warning
        ),
        Err(PolicyError::EmptyId)
    );
    assert_eq!(
        SmallFilePolicy::new(
            "valid",
            one,
            one,
            RatioTrigger::ByteShare(ratio(2, 1)),
            Severity::Warning
        ),
        Err(PolicyError::ShareAboveOne)
    );
}

#[test]
fn policy_identity_tracks_effective_settings_and_canonicalizes_equivalent_fractions() {
    let original = policy(10, 2, RatioTrigger::CountShare(ratio(1, 2)));
    let equivalent = policy(10, 2, RatioTrigger::CountShare(ratio(2, 4)));
    assert_eq!(original.context(), equivalent.context());
    assert_eq!(original.context().rule_id, "layout.small-files");
    assert_eq!(original.context().rule_version, "1");
    for changed in [
        policy(20, 2, RatioTrigger::CountShare(ratio(1, 2))),
        policy(10, 3, RatioTrigger::CountShare(ratio(1, 2))),
        policy(10, 2, RatioTrigger::ByteShare(ratio(1, 2))),
        policy(10, 2, RatioTrigger::CountShare(ratio(2, 3))),
        SmallFilePolicy::new(
            "synthetic-policy",
            NonZeroU64::new(10).unwrap(),
            NonZeroU64::new(2).unwrap(),
            RatioTrigger::CountShare(ratio(1, 2)),
            Severity::Critical,
        )
        .unwrap(),
    ] {
        assert_ne!(
            original.context().policy.revision,
            changed.context().policy.revision
        );
    }
}

#[test]
fn fraction_comparison_near_u64_limits_remains_exact_and_zero_reduces_safely() {
    let left = ratio(u64::MAX - 1, u64::MAX);
    let right = ratio(u64::MAX - 2, u64::MAX - 1);
    assert!(left.is_at_least(right));
    assert!(!right.is_at_least(left));
    assert!(ratio(2, 4).is_at_least(ratio(1, 2)));
    assert!(ratio(1, 2).is_at_least(ratio(2, 4)));
    assert_eq!(ratio(0, u64::MAX).reduced(), (0, 1));
}
