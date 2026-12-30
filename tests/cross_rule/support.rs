use std::num::NonZeroU64;

use lakevitals::{
    checks::{
        partitions::{ImbalanceTrigger, PartitionPolicy},
        ratio::Ratio,
        recency::RecencyPolicy,
        small_files::{RatioTrigger, SmallFilePolicy},
    },
    diagnostics::{DiagnosticResult, DiagnosticRunner, RulePolicies},
    model::{CheckOutcome, Evidence, NormalizedSnapshot, Severity, TableAssessment, UnixMillis},
};

pub const ASSESSED_AT: UnixMillis = UnixMillis(5_000);

pub enum Basis {
    Files,
    Bytes,
}

pub fn policies(basis: Basis) -> RulePolicies {
    let small = match basis {
        Basis::Files => RatioTrigger::CountShare(ratio(1, 4)),
        Basis::Bytes => RatioTrigger::ByteShare(ratio(1, 4)),
    };
    let imbalance = match basis {
        Basis::Files => ImbalanceTrigger::FileShare(ratio(1, 2)),
        Basis::Bytes => ImbalanceTrigger::ByteShare(ratio(1, 2)),
    };
    let cutoff = NonZeroU64::new(100).unwrap();
    let severity = Severity::Warning;
    RulePolicies::new(
        Some(
            SmallFilePolicy::new("regression-files", cutoff, NonZeroU64::MIN, small, severity)
                .unwrap(),
        ),
        Some(
            RecencyPolicy::new("regression-recency", NonZeroU64::new(1_000), 200, severity)
                .unwrap(),
        ),
        Some(
            PartitionPolicy::new(
                "regression-partitions",
                cutoff,
                ratio(1, 3),
                NonZeroU64::new(2).unwrap(),
                imbalance,
                severity,
            )
            .unwrap(),
        ),
    )
}

pub fn ratio(numerator: u64, denominator: u64) -> Ratio {
    Ratio::new(numerator, NonZeroU64::new(denominator).unwrap())
}

pub fn checks(policies: &RulePolicies, source: &NormalizedSnapshot) -> [DiagnosticResult; 3] {
    let TableAssessment::Assessed { snapshot, checks } =
        DiagnosticRunner::new(policies, ASSESSED_AT).evaluate_snapshot(source)
    else {
        panic!("one supplied snapshot should yield a loaded table");
    };
    assert_eq!(snapshot, source.identity);
    checks.try_into().expect("three selected rules")
}

pub fn assert_outcomes(checks: &[DiagnosticResult; 3], expected: [CheckOutcome; 3]) {
    assert_eq!(
        checks.each_ref().map(|check| check.assessment().outcome()),
        expected.each_ref(),
    );
}

pub fn evidence<'a>(check: &'a DiagnosticResult, metric: &str) -> &'a Evidence {
    check
        .assessment()
        .evidence()
        .iter()
        .find(|item| item.metric == metric)
        .unwrap_or_else(|| panic!("expected evidence metric {metric}"))
}
