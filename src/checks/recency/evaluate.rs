use crate::model::{
    CheckAssessment, Metadata, NormalizedSnapshot, UnavailableMetadata, UnavailableReason,
    UnixMillis,
};

use super::{RecencyError, RecencyEvaluation, RecencyPolicy, evidence};

/// Evaluate update recency without I/O or clock reads. Partial timestamps never
/// establish a definitive age, pass or finding. Future complete timestamps fail
/// explicitly, regardless of the policy's overdue grace allowance.
pub fn evaluate_update_recency(
    snapshot: &NormalizedSnapshot,
    policy: &RecencyPolicy,
    assessed_at: UnixMillis,
) -> Result<RecencyEvaluation, RecencyError> {
    let context = policy.context();
    let (age_millis, assessment) = match policy.maximum_age_millis() {
        None => {
            let reason = UnavailableMetadata {
                reason: UnavailableReason::NotCollected,
                detail: "No expected update cadence is configured for this table".into(),
            };
            (
                Metadata::Unavailable(reason.clone()),
                CheckAssessment::not_assessed(context, reason)?,
            )
        }
        Some(maximum_age) => match &snapshot.metadata.last_commit {
            Metadata::Unavailable(reason) => (
                Metadata::Unavailable(reason.clone()),
                CheckAssessment::not_assessed(context, reason.clone())?,
            ),
            Metadata::Partial { reason, .. } => (
                Metadata::Unavailable(UnavailableMetadata {
                    reason: UnavailableReason::NotCollected,
                    detail: format!(
                        "A complete commit timestamp is required to measure age. {reason}"
                    ),
                }),
                CheckAssessment::partial(
                    context,
                    evidence::measurements(
                        &snapshot.metadata.last_commit,
                        policy,
                        assessed_at,
                        None,
                    ),
                    vec![],
                    reason.clone(),
                )?,
            ),
            Metadata::Complete(commit) => {
                // abs_diff represents the entire signed epoch range in u64.
                // Check ordering before interpreting the distance as age.
                let distance = assessed_at.0.abs_diff(commit.timestamp.0);
                if commit.timestamp > assessed_at {
                    return Err(RecencyError::FutureCommit {
                        ahead_millis: distance,
                    });
                }
                let findings = if distance > maximum_age {
                    vec![evidence::finding(distance, maximum_age, policy)]
                } else {
                    vec![]
                };
                (
                    Metadata::Complete(distance),
                    CheckAssessment::completed(
                        context,
                        evidence::measurements(
                            &snapshot.metadata.last_commit,
                            policy,
                            assessed_at,
                            Some(distance),
                        ),
                        findings,
                    )?,
                )
            }
        },
    };
    Ok(RecencyEvaluation {
        snapshot: snapshot.identity.clone(),
        assessed_at,
        age_millis,
        assessment,
    })
}
