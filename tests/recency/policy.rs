use std::num::NonZeroU64;

use lakevitals::checks::recency::{PolicyError, RULE_ID, RULE_VERSION, RecencyPolicy};
use lakevitals::model::Severity;

use super::support::policy;

#[test]
fn invalid_policy_identity_grace_and_duration_overflow_are_rejected() {
    assert_eq!(
        RecencyPolicy::new(" \t", NonZeroU64::new(1), 0, Severity::Warning),
        Err(PolicyError::EmptyId)
    );
    assert_eq!(
        RecencyPolicy::new("static", None, 1, Severity::Warning),
        Err(PolicyError::GraceWithoutCadence)
    );
    for (cadence, grace) in [(u64::MAX, 1), (1, u64::MAX)] {
        assert_eq!(
            RecencyPolicy::new(
                "overflow",
                NonZeroU64::new(cadence),
                grace,
                Severity::Warning
            ),
            Err(PolicyError::DeadlineOverflow)
        );
    }
    // The public API requires NonZeroU64 for configured cadence; zero cannot
    // become a configured policy. CLI parsing also enforces this type boundary.
    assert!("0".parse::<NonZeroU64>().is_err());
    assert!("-1".parse::<NonZeroU64>().is_err());
    assert!("-1".parse::<u64>().is_err());
}

#[test]
fn positive_cadence_zero_grace_and_largest_valid_deadlines_are_supported() {
    let minimum = policy(Some(1), 0);
    assert_eq!(minimum.maximum_age_millis(), Some(1));
    assert_eq!(minimum.expected_cadence_millis().unwrap().get(), 1);
    assert_eq!(minimum.grace_millis(), 0);
    assert_eq!(
        policy(Some(u64::MAX), 0).maximum_age_millis(),
        Some(u64::MAX)
    );
    assert_eq!(
        policy(Some(1), u64::MAX - 1).maximum_age_millis(),
        Some(u64::MAX)
    );
    assert_eq!(policy(None, 0).maximum_age_millis(), None);
}

#[test]
fn effective_policy_revision_is_stable_and_covers_every_decision_setting() {
    let base = policy(Some(1_000), 200);
    let context = base.context();
    assert_eq!(context.rule_id, RULE_ID);
    assert_eq!(context.rule_version, RULE_VERSION);
    assert_eq!(
        context.policy.revision,
        "recency/v1;cadence-ms=1000;grace-ms=200;severity=Warning"
    );
    assert_eq!(context, base.clone().context());
    for changed in [
        policy(Some(1_001), 200),
        policy(Some(1_000), 201),
        policy(None, 0),
        RecencyPolicy::new(
            "synthetic-recency",
            NonZeroU64::new(1_000),
            200,
            Severity::Critical,
        )
        .unwrap(),
    ] {
        assert_ne!(context.policy.revision, changed.context().policy.revision);
    }
    let trimmed = RecencyPolicy::new(
        " synthetic-recency ",
        NonZeroU64::new(1_000),
        200,
        Severity::Warning,
    )
    .unwrap();
    assert_eq!(trimmed.context(), context);
    assert_eq!(base.severity(), Severity::Warning);
}
