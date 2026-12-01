//! Demonstrate commit recency with explicit policy and assessment time.

mod support;

use std::env;
use std::num::NonZeroU64;
use std::path::PathBuf;
use std::process::ExitCode;

use lakevitals::checks::recency::{RecencyPolicy, evaluate_update_recency};
use lakevitals::model::{Severity, UnixMillis};
use lakevitals::sources::delta::LocalDeltaReader;

fn main() -> ExitCode {
    let Some((path, policy, assessed_at)) = arguments() else {
        eprintln!(
            "Usage: cargo run --example check_recency -- <local-table-path> <cadence-ms|none> <grace-ms> <assessment-epoch-ms>"
        );
        eprintln!(
            "Cadence must be positive or none. Grace must be nonnegative and zero without cadence; cadence plus grace must fit u64. Assessment time must fit i64."
        );
        return ExitCode::from(2);
    };
    let collected_at = match support::collection_time() {
        Ok(time) => time,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let snapshot = match LocalDeltaReader::new().read_snapshot(&path, collected_at) {
        Ok(snapshot) => snapshot,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let result = match evaluate_update_recency(&snapshot, &policy, assessed_at) {
        Ok(result) => result,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    println!("Table: {}", result.snapshot.table.id.escape_debug());
    println!("Delta version: {}", result.snapshot.revision);
    println!("Policy: {}", result.assessment.context().policy.revision);
    println!("Assessment epoch ms: {}", result.assessed_at.0);
    println!("Outcome: {:?}", result.assessment.outcome());
    println!("Age coverage: {:?}", result.age_millis.coverage());
    if let Some(age) = result.age_millis.complete_value() {
        println!("Commit age ms: {age}");
    }
    for evidence in result.assessment.evidence() {
        println!(
            "Evidence {}: {:?} ({})",
            evidence.metric,
            evidence.value,
            evidence.provenance.escape_debug()
        );
    }
    for finding in result.assessment.findings() {
        println!("Observation: {}", finding.observation);
        println!("Recommendation: {}", finding.recommendation);
        for limitation in &finding.limitations {
            println!("Limitation: {limitation}");
        }
    }
    // As with check_small_files, evaluated findings or incomplete outcomes exit
    // zero. The future scan command will define its own exit-code contract.
    ExitCode::SUCCESS
}

fn arguments() -> Option<(PathBuf, RecencyPolicy, UnixMillis)> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [path, cadence, grace, assessed_at] = args.as_slice() else {
        return None;
    };
    let cadence = match cadence.to_str()? {
        "none" => None,
        value => Some(value.parse::<NonZeroU64>().ok()?),
    };
    let grace = grace.to_str()?.parse::<u64>().ok()?;
    let assessed_at = UnixMillis(assessed_at.to_str()?.parse::<i64>().ok()?);
    let policy = RecencyPolicy::new("example.recency", cadence, grace, Severity::Warning).ok()?;
    Some((PathBuf::from(path), policy, assessed_at))
}
