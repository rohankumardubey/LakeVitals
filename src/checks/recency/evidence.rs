use crate::model::{
    CommitTimestamp, Comparison, Evidence, Finding, Metadata, MetricValue, Threshold, UnixMillis,
};

use super::RecencyPolicy;

pub(super) fn measurements(
    commit: &Metadata<CommitTimestamp>,
    policy: &RecencyPolicy,
    assessed_at: UnixMillis,
    age_millis: Option<u64>,
) -> Vec<Evidence> {
    let mut values = vec![Evidence {
        metric: "assessment_timestamp".into(),
        value: Metadata::Complete(MetricValue::Timestamp(assessed_at)),
        provenance: "Caller-supplied assessment instant; not snapshot collection time".into(),
    }];
    if let Some(timestamp) = commit.collected_value() {
        values.push(Evidence {
            metric: "commit_timestamp".into(),
            value: match commit {
                Metadata::Partial { reason, .. } => Metadata::Partial {
                    value: MetricValue::Timestamp(timestamp.timestamp),
                    reason: reason.clone(),
                },
                _ => Metadata::Complete(MetricValue::Timestamp(timestamp.timestamp)),
            },
            provenance: timestamp.provenance.clone(),
        });
    }
    if let Some(age) = age_millis {
        values.push(Evidence {
            metric: "commit_age_millis".into(),
            value: Metadata::Complete(MetricValue::DurationMillis(age)),
            provenance: "Assessment timestamp minus complete commit timestamp".into(),
        });
    }
    let policy_provenance = format!("Effective policy: {}", policy.context().policy.revision);
    for (metric, duration) in [
        (
            "expected_cadence_millis",
            policy.expected_cadence_millis().map(|value| value.get()),
        ),
        ("grace_millis", Some(policy.grace_millis())),
        ("maximum_age_millis", policy.maximum_age_millis()),
    ] {
        if let Some(duration) = duration {
            values.push(Evidence {
                metric: metric.into(),
                value: Metadata::Complete(MetricValue::DurationMillis(duration)),
                provenance: policy_provenance.clone(),
            });
        }
    }
    values
}

pub(super) fn finding(age: u64, maximum_age: u64, policy: &RecencyPolicy) -> Finding {
    Finding {
        severity: policy.severity(),
        observation: format!(
            "The latest commit is {age} ms old, exceeding the configured cadence plus grace of {maximum_age} ms"
        ),
        thresholds: vec![Threshold {
            metric: "commit_age_millis".into(),
            comparison: Comparison::GreaterThan,
            value: MetricValue::DurationMillis(maximum_age),
        }],
        likely_impact: "The table may have missed its expected update schedule; upstream process health was not measured".into(),
        recommendation: "Review the table's expected cadence and grace, then inspect upstream update processes and source timestamps before taking action".into(),
        limitations: vec![
            "Commit recency does not measure event-time freshness or ingestion delay".into(),
            "Metadata-only and maintenance commits can update the commit timestamp without new business data".into(),
            "No upstream process checks or source changes were executed".into(),
        ],
    }
}
