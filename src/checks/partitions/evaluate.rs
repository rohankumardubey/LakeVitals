use crate::model::{
    CheckAssessment, Metadata, NormalizedSnapshot, UnavailableMetadata, UnavailableReason,
};

use super::{
    ImbalanceTrigger, PartitionError, PartitionEvaluation, PartitionPolicy, evidence,
    profile_partitions,
};

/// Evaluate a combined tiny-partition/concentration policy. Incomplete profiles
/// never establish a table-wide pass or finding. Applicability requires the
/// configured minimum partition count and a defined selected imbalance share.
pub fn evaluate_partitions(
    snapshot: &NormalizedSnapshot,
    policy: &PartitionPolicy,
) -> Result<PartitionEvaluation, PartitionError> {
    let profile = profile_partitions(
        &snapshot.metadata.partition_columns,
        &snapshot.metadata.active_files,
        policy.tiny_cutoff_bytes(),
    )?;
    let context = policy.context();
    let assessment = match &profile {
        Metadata::Unavailable(reason) => CheckAssessment::not_assessed(context, reason.clone())?,
        Metadata::Partial { value, reason } => CheckAssessment::partial(
            context,
            evidence::measurements(value, Some(reason)),
            vec![],
            reason.clone(),
        )?,
        Metadata::Complete(value)
            if value.observed_partition_count < policy.minimum_partitions().get() =>
        {
            CheckAssessment::not_assessed(
                context,
                UnavailableMetadata {
                    reason: UnavailableReason::NotCollected,
                    detail: format!(
                        "{} observed partitions are below the configured minimum of {}",
                        value.observed_partition_count,
                        policy.minimum_partitions()
                    ),
                },
            )?
        }
        Metadata::Complete(value) => {
            let concentration = match policy.imbalance() {
                ImbalanceTrigger::FileShare(_) => value.largest_partition_file_share(),
                ImbalanceTrigger::ByteShare(_) => value.largest_partition_byte_share(),
            };
            match concentration {
                None => CheckAssessment::not_assessed(context, UnavailableMetadata {
                    reason: UnavailableReason::Missing,
                    detail: "The configured byte-share imbalance criterion is undefined because measured bytes are zero".into(),
                })?,
                Some(share) => {
                    let mut findings = Vec::new();
                    if value.tiny_partition_count > 0 && value.measured_tiny_partition_share()
                        .is_some_and(|share| share.is_at_least(policy.minimum_tiny_share())) {
                        findings.push(evidence::tiny_finding(value, policy));
                    }
                    if share.is_at_least(policy.imbalance().minimum()) {
                        findings.push(evidence::imbalance_finding(share, policy));
                    }
                    CheckAssessment::completed(context, evidence::measurements(value, None), findings)?
                }
            }
        }
    };
    Ok(PartitionEvaluation {
        snapshot: snapshot.identity.clone(),
        profile,
        assessment,
    })
}
