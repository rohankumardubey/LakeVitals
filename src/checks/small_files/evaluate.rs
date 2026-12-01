use crate::model::{
    CheckAssessment, Metadata, NormalizedSnapshot, UnavailableMetadata, UnavailableReason,
};

use super::super::file_sizes::profile_file_sizes;
use super::{RatioTrigger, SmallFileError, SmallFileEvaluation, SmallFilePolicy, evidence};

/// Evaluate one explicit policy. Partial measurements are returned for inspection
/// but cannot establish a full-table policy finding or a pass.
pub fn evaluate_small_files(
    snapshot: &NormalizedSnapshot,
    policy: &SmallFilePolicy,
) -> Result<SmallFileEvaluation, SmallFileError> {
    let profile = profile_file_sizes(&snapshot.metadata.active_files, policy.cutoff_bytes())?;
    let context = policy.context();
    let assessment = match &profile {
        Metadata::Unavailable(reason) => CheckAssessment::not_assessed(context, reason.clone())?,
        Metadata::Partial { value, reason } if value.measured_file_count == 0 => {
            CheckAssessment::not_assessed(context, no_complete_sizes(snapshot, reason))?
        }
        Metadata::Partial { value, reason } => CheckAssessment::partial(
            context,
            evidence::measurements(value, Some(reason)),
            vec![],
            reason.clone(),
        )?,
        Metadata::Complete(value) if value.observed_file_count == 0 => {
            // No files means no small-file layout issue. Undefined shares are
            // omitted; they are never invented as 0/0 or used as evidence.
            CheckAssessment::completed(context, evidence::measurements(value, None), vec![])?
        }
        Metadata::Complete(value) => {
            let share = match policy.trigger() {
                RatioTrigger::CountShare(_) => value.measured_count_share(),
                RatioTrigger::ByteShare(_) => value.measured_byte_share(),
            };
            match share {
                Some(share) => {
                    let findings = if value.small_file_count >= policy.minimum_small_files().get()
                        && share.is_at_least(policy.trigger().minimum())
                    { vec![evidence::finding(value, policy)] } else { vec![] };
                    CheckAssessment::completed(context, evidence::measurements(value, None), findings)?
                }
                None => CheckAssessment::not_assessed(context, UnavailableMetadata {
                    reason: UnavailableReason::Missing,
                    detail: "The configured byte-share criterion is undefined because the total measured bytes are zero".into(),
                })?,
            }
        }
    };
    Ok(SmallFileEvaluation {
        snapshot: snapshot.identity.clone(),
        profile,
        assessment,
    })
}

fn no_complete_sizes(snapshot: &NormalizedSnapshot, detail: &str) -> UnavailableMetadata {
    let mut uniform = None;
    if let Some(files) = snapshot.metadata.active_files.collected_value() {
        for file in files {
            let kind = match &file.size_bytes {
                Metadata::Unavailable(reason) => reason.reason,
                _ => UnavailableReason::NotCollected,
            };
            match uniform {
                None => uniform = Some(kind),
                Some(previous) if previous != kind => {
                    uniform = Some(UnavailableReason::NotCollected);
                    break;
                }
                _ => {}
            }
        }
    }
    UnavailableMetadata {
        reason: uniform.unwrap_or(UnavailableReason::NotCollected),
        detail: format!("No complete file sizes are available for this check. {detail}"),
    }
}
