//! Demonstrate a small-file policy with all thresholds supplied explicitly.

mod support;

use std::env;
use std::num::NonZeroU64;
use std::path::PathBuf;
use std::process::ExitCode;

use lakevitals::checks::ratio::Ratio;
use lakevitals::checks::small_files::{RatioTrigger, SmallFilePolicy, evaluate_small_files};
use lakevitals::model::Severity;
use lakevitals::sources::delta::LocalDeltaReader;

fn main() -> ExitCode {
    let Some((path, policy)) = arguments() else {
        eprintln!(
            "Usage: cargo run --example check_small_files -- <local-table-path> <cutoff-bytes> <minimum-small-count> <count|bytes> <share-numerator> <share-denominator>"
        );
        eprintln!(
            "Cutoff, minimum count and denominator must be positive; the share must be between zero and one."
        );
        return ExitCode::from(2);
    };
    let now = match support::collection_time() {
        Ok(time) => time,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let snapshot = match LocalDeltaReader::new().read_snapshot(&path, now) {
        Ok(snapshot) => snapshot,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let result = match evaluate_small_files(&snapshot, &policy) {
        Ok(result) => result,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    println!("Table: {}", result.snapshot.table.id.escape_debug());
    println!("Delta version: {}", result.snapshot.revision);
    println!("Policy: {}", result.assessment.context().policy.revision);
    println!("Outcome: {:?}", result.assessment.outcome());
    println!("Profile coverage: {:?}", result.profile.coverage());
    if let Some(profile) = result.profile.collected_value() {
        println!(
            "Measured files: {} / {} observed",
            profile.measured_file_count, profile.observed_file_count
        );
        println!("Measured small files: {}", profile.small_file_count);
        println!(
            "Measured small-file bytes: {} / {} measured bytes",
            profile.small_file_bytes, profile.measured_bytes
        );
        println!(
            "Count share: {}",
            display_ratio(profile.measured_count_share())
        );
        println!(
            "Byte share: {}",
            display_ratio(profile.measured_byte_share())
        );
        if let Some(distribution) = profile.distribution {
            println!(
                "Size bytes: min={}, p50={}, p95={}, p99={}, max={}",
                distribution.min_bytes,
                distribution.p50_bytes,
                distribution.p95_bytes,
                distribution.p99_bytes,
                distribution.max_bytes
            );
        }
    }
    for finding in result.assessment.findings() {
        println!("Observation: {}", finding.observation);
        println!("Recommendation: {}", finding.recommendation);
    }
    // This demonstration exits successfully for any evaluated outcome, including
    // findings or incomplete assessment. It does not define future scan exit codes.
    ExitCode::SUCCESS
}

fn arguments() -> Option<(PathBuf, SmallFilePolicy)> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [path, cutoff, minimum_count, basis, numerator, denominator] = args.as_slice() else {
        return None;
    };
    let cutoff = cutoff.to_str()?.parse::<NonZeroU64>().ok()?;
    let minimum_count = minimum_count.to_str()?.parse::<NonZeroU64>().ok()?;
    let numerator = numerator.to_str()?.parse::<u64>().ok()?;
    let denominator = denominator.to_str()?.parse::<NonZeroU64>().ok()?;
    let ratio = Ratio::new(numerator, denominator);
    let trigger = match basis.to_str()? {
        "count" => RatioTrigger::CountShare(ratio),
        "bytes" => RatioTrigger::ByteShare(ratio),
        _ => return None,
    };
    let policy = SmallFilePolicy::new(
        "example.small-files",
        cutoff,
        minimum_count,
        trigger,
        Severity::Warning,
    )
    .ok()?;
    Some((PathBuf::from(path), policy))
}

fn display_ratio(ratio: Option<Ratio>) -> String {
    match ratio {
        Some(ratio) => format!("{}/{}", ratio.numerator(), ratio.denominator()),
        None => "undefined (zero denominator)".into(),
    }
}
