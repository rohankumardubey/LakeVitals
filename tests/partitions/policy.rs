use std::num::NonZeroU64;

use lakevitals::checks::partitions::{
    ImbalanceTrigger, PartitionPolicy, PolicyError, RULE_ID, RULE_VERSION,
};
use lakevitals::model::Severity;

use super::support::{policy, ratio};

#[test]
fn invalid_identity_samples_and_share_ranges_are_rejected() {
    let make = |id, tiny, minimum, imbalance| {
        PartitionPolicy::new(
            id,
            NonZeroU64::new(100).unwrap(),
            tiny,
            NonZeroU64::new(minimum).unwrap(),
            ImbalanceTrigger::FileShare(imbalance),
            Severity::Warning,
        )
    };
    assert_eq!(
        make(" \t", ratio(1, 2), 2, ratio(3, 4)),
        Err(PolicyError::EmptyId)
    );
    assert_eq!(
        make("test", ratio(1, 2), 1, ratio(3, 4)),
        Err(PolicyError::TooFewPartitions)
    );
    assert_eq!(
        make("test", ratio(3, 2), 2, ratio(3, 4)),
        Err(PolicyError::ShareAboveOne)
    );
    assert_eq!(
        make("test", ratio(1, 2), 2, ratio(5, 4)),
        Err(PolicyError::ShareAboveOne)
    );
    assert_eq!(
        make("test", ratio(1, 2), 2, ratio(0, 4)),
        Err(PolicyError::ZeroImbalanceShare)
    );
    assert!(make("test", ratio(0, 1), 2, ratio(1, 1)).is_ok());
}

#[test]
fn effective_revision_tracks_all_settings_and_canonicalizes_equivalent_ratios() {
    let base = policy(
        100,
        ratio(1, 2),
        2,
        ImbalanceTrigger::FileShare(ratio(3, 4)),
    );
    let context = base.context();
    assert_eq!(context.rule_id, RULE_ID);
    assert_eq!(context.rule_version, RULE_VERSION);
    assert_eq!(
        context.policy.revision,
        "partitions/v1;tiny-cutoff=100;tiny-share=1/2;min-partitions=2;basis=largest_partition_file_share;imbalance-share=3/4;severity=Warning"
    );
    let equivalent = policy(
        100,
        ratio(2, 4),
        2,
        ImbalanceTrigger::FileShare(ratio(6, 8)),
    );
    assert_eq!(context, equivalent.context());
    for changed in [
        policy(
            101,
            ratio(1, 2),
            2,
            ImbalanceTrigger::FileShare(ratio(3, 4)),
        ),
        policy(
            100,
            ratio(1, 3),
            2,
            ImbalanceTrigger::FileShare(ratio(3, 4)),
        ),
        policy(
            100,
            ratio(1, 2),
            3,
            ImbalanceTrigger::FileShare(ratio(3, 4)),
        ),
        policy(
            100,
            ratio(1, 2),
            2,
            ImbalanceTrigger::ByteShare(ratio(3, 4)),
        ),
        policy(
            100,
            ratio(1, 2),
            2,
            ImbalanceTrigger::FileShare(ratio(4, 5)),
        ),
        PartitionPolicy::new(
            "synthetic-partitions",
            NonZeroU64::new(100).unwrap(),
            ratio(1, 2),
            NonZeroU64::new(2).unwrap(),
            ImbalanceTrigger::FileShare(ratio(3, 4)),
            Severity::Critical,
        )
        .unwrap(),
    ] {
        assert_ne!(context.policy.revision, changed.context().policy.revision);
    }
    let trimmed = PartitionPolicy::new(
        " synthetic-partitions ",
        base.tiny_cutoff_bytes(),
        base.minimum_tiny_share(),
        base.minimum_partitions(),
        base.imbalance(),
        base.severity(),
    )
    .unwrap();
    assert_eq!(context, trimmed.context());
}
