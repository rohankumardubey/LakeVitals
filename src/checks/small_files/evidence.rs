use crate::model::{Comparison, Evidence, Finding, Metadata, MetricValue, Threshold};

use super::super::file_sizes::FileSizeProfile;
use super::SmallFilePolicy;

pub(super) fn measurements(
    profile: &FileSizeProfile,
    partial_reason: Option<&str>,
) -> Vec<Evidence> {
    let mut values = vec![
        (
            "observed_file_count",
            MetricValue::Count(profile.observed_file_count),
        ),
        (
            "measured_file_count",
            MetricValue::Count(profile.measured_file_count),
        ),
        (
            "unmeasured_file_count",
            MetricValue::Count(profile.unmeasured_file_count),
        ),
        ("measured_bytes", MetricValue::Bytes(profile.measured_bytes)),
        (
            "small_file_count",
            MetricValue::Count(profile.small_file_count),
        ),
        (
            "small_file_bytes",
            MetricValue::Bytes(profile.small_file_bytes),
        ),
    ];
    for (name, ratio) in [
        ("small_file_count_share", profile.measured_count_share()),
        ("small_file_byte_share", profile.measured_byte_share()),
        ("observed_size_coverage", profile.observed_size_coverage()),
    ] {
        if let Some(ratio) = ratio {
            values.push((name, ratio.into()));
        }
    }
    if let Some(distribution) = profile.distribution {
        values.extend([
            (
                "file_size_min_bytes",
                MetricValue::Bytes(distribution.min_bytes),
            ),
            (
                "file_size_p50_bytes",
                MetricValue::Bytes(distribution.p50_bytes),
            ),
            (
                "file_size_p95_bytes",
                MetricValue::Bytes(distribution.p95_bytes),
            ),
            (
                "file_size_p99_bytes",
                MetricValue::Bytes(distribution.p99_bytes),
            ),
            (
                "file_size_max_bytes",
                MetricValue::Bytes(distribution.max_bytes),
            ),
        ]);
    }
    values
        .into_iter()
        .map(|(metric, value)| Evidence {
            metric: metric.into(),
            value: match partial_reason {
                Some(reason) => Metadata::Partial {
                    value,
                    reason: reason.into(),
                },
                None => Metadata::Complete(value),
            },
            provenance:
                "NormalizedSnapshot.metadata.active_files; complete sizes only; no data-file reads"
                    .into(),
        })
        .collect()
}

pub(super) fn finding(profile: &FileSizeProfile, policy: &SmallFilePolicy) -> Finding {
    Finding {
        severity: policy.severity(),
        observation: format!(
            "{} of {} active files are smaller than {} bytes and meet the configured {} criterion",
            profile.small_file_count, profile.observed_file_count, policy.cutoff_bytes(), policy.trigger().metric()
        ),
        thresholds: vec![
            Threshold { metric: "file_size_bytes".into(), comparison: Comparison::LessThan, value: MetricValue::Bytes(policy.cutoff_bytes().get()) },
            Threshold { metric: "small_file_count".into(), comparison: Comparison::GreaterThanOrEqual, value: MetricValue::Count(policy.minimum_small_files().get()) },
            Threshold { metric: policy.trigger().metric().into(), comparison: Comparison::GreaterThanOrEqual, value: policy.trigger().minimum().into() },
        ],
        likely_impact: "Small-file layouts may increase file-planning and per-file read overhead; workload impact was not measured".into(),
        recommendation: "Review write batching and evaluate compaction against the table's workload and maintenance requirements".into(),
        limitations: vec![
            "File-size thresholds are workload-dependent; this is a layout signal, not measured query latency or cost savings".into(),
            "No compaction or source changes were executed".into(),
        ],
    }
}
