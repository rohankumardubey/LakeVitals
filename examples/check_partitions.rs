//! Demonstrate an explicit partition-layout policy on a compatible local table.

mod support;

use std::env;
use std::num::NonZeroU64;
use std::path::PathBuf;
use std::process::ExitCode;

use lakevitals::checks::partitions::{ImbalanceTrigger, PartitionPolicy, evaluate_partitions};
use lakevitals::checks::ratio::Ratio;
use lakevitals::model::Severity;
use lakevitals::report::{ReportMetric, ReportOutcome};

fn main() -> ExitCode {
    let Some((path, policy)) = arguments() else {
        eprintln!(
            "Usage: cargo run --example check_partitions -- <local-table-path> <tiny-cutoff-bytes> <tiny-share-numerator> <tiny-share-denominator> <minimum-partitions> <files|bytes> <imbalance-numerator> <imbalance-denominator>"
        );
        eprintln!(
            "Cutoff and denominators must be positive; minimum partitions must be at least two; tiny share must be in [0,1] and imbalance share in (0,1]."
        );
        return ExitCode::from(2);
    };
    let result = (|| -> Result<_, Box<dyn std::error::Error>> {
        let collected_at = support::collection_time()?;
        let snapshot = support::read_local_snapshot(&path, collected_at)?;
        Ok(evaluate_partitions(&snapshot, &policy)?)
    })();
    let result = match result {
        Ok(result) => result,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    support::print_revision(&result.snapshot);
    println!("Policy: {}", result.assessment.context().policy.revision);
    println!(
        "Outcome: {:?}",
        ReportOutcome::from(result.assessment.outcome())
    );
    println!("Profile coverage: {:?}", result.profile.coverage());
    if let Some(profile) = result.profile.collected_value() {
        println!("Partition column count: {}", profile.columns.len());
        println!("Observed partitions: {}", profile.observed_partition_count);
    }
    for evidence in result.assessment.evidence() {
        println!(
            "Evidence {}: {:?} ({:?})",
            evidence.metric,
            evidence.value.collected_value().map(ReportMetric::from),
            evidence.value.coverage()
        );
    }
    for finding in result.assessment.findings() {
        println!("Observation: {}", finding.observation);
        println!("Recommendation: {}", finding.recommendation);
        for limitation in &finding.limitations {
            println!("Limitation: {limitation}");
        }
    }
    // This example does not define the future scan command's exit-code contract.
    ExitCode::SUCCESS
}

fn arguments() -> Option<(PathBuf, PartitionPolicy)> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [
        path,
        cutoff,
        tiny_n,
        tiny_d,
        minimum,
        basis,
        imbalance_n,
        imbalance_d,
    ] = args.as_slice()
    else {
        return None;
    };
    let cutoff = cutoff.to_str()?.parse::<NonZeroU64>().ok()?;
    let tiny = Ratio::new(
        tiny_n.to_str()?.parse().ok()?,
        tiny_d.to_str()?.parse().ok()?,
    );
    let minimum = minimum.to_str()?.parse::<NonZeroU64>().ok()?;
    let imbalance = Ratio::new(
        imbalance_n.to_str()?.parse().ok()?,
        imbalance_d.to_str()?.parse().ok()?,
    );
    let imbalance = match basis.to_str()? {
        "files" => ImbalanceTrigger::FileShare(imbalance),
        "bytes" => ImbalanceTrigger::ByteShare(imbalance),
        _ => return None,
    };
    let policy = PartitionPolicy::new(
        "example.partitions",
        cutoff,
        tiny,
        minimum,
        imbalance,
        Severity::Warning,
    )
    .ok()?;
    Some((PathBuf::from(path), policy))
}
