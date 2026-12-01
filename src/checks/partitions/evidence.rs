use crate::model::{Comparison, Evidence, Finding, Metadata, MetricValue, Threshold};

use super::super::{distribution::Distribution, ratio::Ratio};
use super::{ImbalanceTrigger, PartitionPolicy, PartitionProfile};

pub(super) fn measurements(
    profile: &PartitionProfile,
    partial_reason: Option<&str>,
) -> Vec<Evidence> {
    let mut values = vec![
        (
            "observed_file_count",
            MetricValue::Count(profile.observed_file_count),
        ),
        (
            "grouped_file_count",
            MetricValue::Count(profile.grouped_file_count),
        ),
        (
            "measured_file_count",
            MetricValue::Count(profile.measured_file_count),
        ),
        ("measured_bytes", MetricValue::Bytes(profile.measured_bytes)),
        (
            "observed_partition_count",
            MetricValue::Count(profile.observed_partition_count),
        ),
        (
            "fully_sized_partition_count",
            MetricValue::Count(profile.fully_sized_partition_count),
        ),
        (
            "tiny_partition_count",
            MetricValue::Count(profile.tiny_partition_count),
        ),
    ];
    for (name, value) in [
        ("observed_key_coverage", profile.observed_key_coverage()),
        ("grouped_size_coverage", profile.grouped_size_coverage()),
        (
            "tiny_partition_share",
            profile.measured_tiny_partition_share(),
        ),
        (
            "largest_partition_file_share",
            profile.largest_partition_file_share(),
        ),
        (
            "largest_partition_byte_share",
            profile.largest_partition_byte_share(),
        ),
    ] {
        if let Some(value) = value {
            values.push((name, value.into()));
        }
    }
    for (distribution, names, unit) in [
        (
            profile.file_count_distribution,
            [
                "partition_files_min",
                "partition_files_p50",
                "partition_files_p95",
                "partition_files_p99",
                "partition_files_max",
            ],
            MetricValue::Count as fn(u64) -> MetricValue,
        ),
        (
            profile.byte_distribution,
            [
                "partition_bytes_min",
                "partition_bytes_p50",
                "partition_bytes_p95",
                "partition_bytes_p99",
                "partition_bytes_max",
            ],
            MetricValue::Bytes as fn(u64) -> MetricValue,
        ),
    ] {
        if let Some(Distribution {
            min,
            p50,
            p95,
            p99,
            max,
        }) = distribution
        {
            values.extend(
                names
                    .into_iter()
                    .zip([min, p50, p95, p99, max])
                    .map(|(name, value)| (name, unit(value))),
            );
        }
    }
    values.into_iter().map(|(metric, value)| Evidence {
        metric: metric.into(),
        value: match partial_reason {
            Some(reason) => Metadata::Partial { value, reason: reason.into() },
            None => Metadata::Complete(value),
        },
        provenance: "NormalizedSnapshot.metadata.partition_columns and active_files; observed groups with complete keys; bytes use complete sizes only; no data-file reads".into(),
    }).collect()
}

pub(super) fn tiny_finding(profile: &PartitionProfile, policy: &PartitionPolicy) -> Finding {
    Finding {
        severity: policy.severity(),
        observation: format!(
            "{} of {} fully sized partitions are smaller than {} bytes and meet the configured tiny-partition share",
            profile.tiny_partition_count, profile.fully_sized_partition_count, policy.tiny_cutoff_bytes()
        ),
        thresholds: vec![
            Threshold { metric: "partition_bytes".into(), comparison: Comparison::LessThan, value: MetricValue::Bytes(policy.tiny_cutoff_bytes().get()) },
            Threshold { metric: "tiny_partition_count".into(), comparison: Comparison::GreaterThanOrEqual, value: MetricValue::Count(1) },
            Threshold { metric: "tiny_partition_share".into(), comparison: Comparison::GreaterThanOrEqual, value: policy.minimum_tiny_share().into() },
            sample_threshold(policy),
        ],
        likely_impact: "Many low-volume partitions may add metadata and planning overhead; workload impact was not measured".into(),
        recommendation: "Review partition granularity and update volume against actual query filters before considering layout changes".into(),
        limitations: limitations(),
    }
}

pub(super) fn imbalance_finding(share: Ratio, policy: &PartitionPolicy) -> Finding {
    let basis = match policy.imbalance() {
        ImbalanceTrigger::FileShare(_) => "grouped active files",
        ImbalanceTrigger::ByteShare(_) => "measured bytes",
    };
    Finding {
        severity: policy.severity(),
        observation: format!(
            "The largest partition contains {}/{} of the {basis}, meeting the configured concentration threshold",
            share.numerator(), share.denominator()
        ),
        thresholds: vec![
            Threshold { metric: policy.imbalance().metric().into(), comparison: Comparison::GreaterThanOrEqual, value: policy.imbalance().minimum().into() },
            sample_threshold(policy),
        ],
        likely_impact: "File or byte concentration can merit layout review; it does not establish workload skew or query latency".into(),
        recommendation: "Compare partition volumes with workload filters and write patterns before considering repartitioning or clustering".into(),
        limitations: limitations(),
    }
}

fn sample_threshold(policy: &PartitionPolicy) -> Threshold {
    Threshold {
        metric: "observed_partition_count".into(),
        comparison: Comparison::GreaterThanOrEqual,
        value: MetricValue::Count(policy.minimum_partitions().get()),
    }
}

fn limitations() -> Vec<String> {
    vec![
        "Thresholds depend on the workload; layout signals do not measure workload skew, query performance or cost savings".into(),
        "Only active-file identity partitions were assessed; no table changes were executed".into(),
    ]
}
