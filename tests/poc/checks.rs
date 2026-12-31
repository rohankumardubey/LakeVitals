use serde_json::{Value, json};

use super::{
    expected::{Loaded, Outcome, RULES, Rule},
    fixtures::Timestamps,
};

pub fn verify_loaded(
    table: &Value,
    article: &str,
    number: usize,
    times: Timestamps,
    assessed_at: i64,
    loaded: &Loaded,
) {
    let checks = table["checks"].as_array().unwrap();
    assert_eq!(checks.len(), RULES.len());
    let sections: Vec<_> = article.split(r#"<li class="check" id=""#).skip(1).collect();
    assert_eq!(sections.len(), RULES.len());
    for (index, ((wire, section), rule)) in checks.iter().zip(sections).zip(&RULES).enumerate() {
        assert!(section.starts_with(&format!("table-{number}-check-{}\"", index + 1)));
        assert!(section.contains(&format!("<h4>{}</h4>", rule.label)));
        assert_context(&wire["context"], section, rule);
        let outcome = loaded.outcomes[index];
        let finding = match outcome {
            Outcome::Passed => {
                assert_status(wire, section, "passed", "Passed");
                None
            }
            Outcome::NoCommitTimestamp => {
                assert_unassessed(
                    wire,
                    section,
                    "missing",
                    "no_complete_commit_timestamp",
                    "A complete commit timestamp is required.",
                );
                assert_eq!(wire["details"]["age_ms"]["status"], "unavailable");
                assert!(!section.contains("<code>commit_age_millis</code>"));
                None
            }
            Outcome::InsufficientPartitions => {
                assert_unassessed(
                    wire,
                    section,
                    "not_collected",
                    "insufficient_partitions",
                    "The observed partition count is below the policy minimum.",
                );
                assert_eq!(
                    wire["details"]["profile"]["value"]["observed_partitions"],
                    "0"
                );
                assert!(section.contains(
                    "0 observed partitions, 0 fully sized partitions, 0 measured bytes."
                ));
                None
            }
            Outcome::Fragmented | Outcome::Overdue | Outcome::Imbalanced => {
                assert_status(wire, section, "findings", "Findings");
                Some(outcome)
            }
        };
        let findings = wire["findings"].as_array().unwrap();
        let count = usize::from(finding.is_some());
        assert_eq!(findings.len(), count, "{}", rule.id);
        assert_eq!(
            section
                .matches(r#"class="finding-detail finding-content""#)
                .count(),
            count
        );

        match (index, outcome) {
            (0, _) => assert_file_sizes(wire, section, loaded),
            (_, Outcome::NoCommitTimestamp | Outcome::InsufficientPartitions) => {}
            (1, _) => {
                let commit = if matches!(outcome, Outcome::Overdue) {
                    times.overdue
                } else {
                    times.recent
                };
                assert_recency(wire, section, assessed_at, commit);
            }
            (2, _) => assert_partitions(wire, section, loaded),
            _ => unreachable!("fixture has three rules"),
        }
        if let Some(finding) = finding {
            let age = u64::try_from(assessed_at - times.overdue).unwrap();
            assert_finding(&findings[0], section, finding, age);
        }
    }
}

pub fn assert_context(context: &Value, html: &str, rule: &Rule) {
    assert_eq!(
        context,
        &json!({
            "rule_id": rule.id, "rule_version": "1",
            "policy_id": rule.policy, "policy_revision": rule.revision
        })
    );
    for (label, value) in [
        ("Rule", rule.id),
        ("Rule version", "1"),
        ("Policy", rule.policy),
        ("Policy revision", rule.revision),
    ] {
        assert!(
            html.contains(&format!("<dt>{label}</dt><dd><code>{value}</code>")),
            "{}",
            rule.id
        );
    }
}

fn assert_status(wire: &Value, html: &str, status: &str, label: &str) {
    assert_eq!(
        wire["outcome"]["status"], status,
        "{}",
        wire["context"]["rule_id"]
    );
    assert!(html.contains(&format!(">{label}</span>")), "{label}");
}

fn assert_unassessed(wire: &Value, html: &str, code: &str, detail: &str, message: &str) {
    assert_status(wire, html, "not_assessed", "Not assessed");
    assert_eq!(
        wire["outcome"]["reason"],
        json!({ "code": code, "detail": detail })
    );
    assert_eq!(wire["evidence"], json!([]));
    assert!(html.contains(message));
    assert!(!html.contains("<caption>Measured evidence</caption>"));
}

fn assert_file_sizes(wire: &Value, html: &str, loaded: &Loaded) {
    use Metric::{Bytes, Count, Ratio};
    for (name, value) in [
        ("observed_file_count", Count(loaded.files)),
        ("measured_file_count", Count(loaded.files)),
        ("measured_bytes", Bytes(loaded.bytes)),
        ("small_file_count", Count(loaded.small_files)),
        ("small_file_bytes", Bytes(loaded.small_bytes)),
    ] {
        assert_metric(wire, html, name, value);
    }
    if let Some(median) = loaded.median_bytes {
        assert_metric(wire, html, "file_size_p50_bytes", Bytes(median));
        assert_metric(
            wire,
            html,
            "small_file_count_share",
            Ratio(loaded.small_files, loaded.files),
        );
        assert_metric(
            wire,
            html,
            "small_file_byte_share",
            Ratio(loaded.small_bytes, loaded.bytes),
        );
    } else {
        for metric in [
            "small_file_count_share",
            "small_file_byte_share",
            "file_size_p50_bytes",
        ] {
            assert!(
                !wire["evidence"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|entry| entry["metric"] == metric)
            );
            assert!(!html.contains(&format!("<code>{metric}</code>")));
        }
    }
}

fn assert_recency(wire: &Value, html: &str, assessed_at: i64, commit: i64) {
    let age = u64::try_from(assessed_at - commit).unwrap();
    let timestamp = assert_metric(wire, html, "commit_timestamp", Metric::Time(commit));
    assert_eq!(timestamp["provenance"], "delta_commit_timestamp");
    assert!(html.contains("<td>Delta commit timestamp</td>"));
    assert_metric(
        wire,
        html,
        "assessment_timestamp",
        Metric::Time(assessed_at),
    );
    assert_metric(wire, html, "commit_age_millis", Metric::Duration(age));
    assert_metric(
        wire,
        html,
        "maximum_age_millis",
        Metric::Duration(90_000_000),
    );
    assert_eq!(wire["details"]["age_ms"]["value"], age.to_string());
}

fn assert_partitions(wire: &Value, html: &str, loaded: &Loaded) {
    assert_metric(wire, html, "observed_partition_count", Metric::Count(2));
    assert_metric(wire, html, "tiny_partition_count", Metric::Count(0));
    assert_metric(wire, html, "measured_bytes", Metric::Bytes(loaded.bytes));
    assert_metric(
        wire,
        html,
        "largest_partition_byte_share",
        Metric::Ratio(loaded.largest_partition_bytes, loaded.bytes),
    );
}

fn assert_metric<'a>(wire: &'a Value, html: &str, name: &str, expected: Metric) -> &'a Value {
    let evidence = wire["evidence"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["metric"] == name)
        .unwrap_or_else(|| panic!("missing evidence {name}"));
    assert_eq!(
        evidence["value"],
        json!({"status": "complete", "value": expected.wire()}),
        "{name}"
    );
    assert!(html.contains("<thead><tr><th scope=\"col\">Metric</th>"));
    assert!(
        html.contains(&format!(
            "<th scope=\"row\"><code>{name}</code></th><td>{}</td><td>Complete</td>",
            expected.label()
        )),
        "{name}"
    );
    evidence
}

#[derive(Clone, Copy)]
enum Metric {
    Count(u64),
    Bytes(u64),
    Ratio(u64, u64),
    Time(i64),
    Duration(u64),
}

impl Metric {
    fn wire(self) -> Value {
        match self {
            Self::Count(n) => json!({"unit": "count", "value": n.to_string()}),
            Self::Bytes(n) => json!({"unit": "bytes", "value": n.to_string()}),
            Self::Ratio(n, d) => {
                json!({"unit": "ratio", "numerator": n.to_string(), "denominator": d.to_string()})
            }
            Self::Time(n) => json!({"unit": "timestamp_utc_ms", "value": n.to_string()}),
            Self::Duration(n) => json!({"unit": "duration_ms", "value": n.to_string()}),
        }
    }

    fn label(self) -> String {
        match self {
            Self::Count(n) => format!("{n} count"),
            Self::Bytes(n) => format!("{n} bytes"),
            Self::Ratio(n, d) => format!("{n} / {d}"),
            Self::Time(n) => format!("{n} ms since Unix epoch (UTC)"),
            Self::Duration(n) => format!("{n} ms"),
        }
    }
}

fn assert_finding(finding: &Value, html: &str, outcome: Outcome, overdue_age: u64) {
    use Metric::{Bytes, Count, Duration, Ratio};
    let (severity, observation, action, limit, thresholds): (_, _, _, _, &[Threshold]) =
        match outcome {
            Outcome::Fragmented => (
                "info",
                "2 of 4 active files are smaller than 1024 bytes".into(),
                "Review write batching",
                "No compaction or source changes were executed",
                &[
                    Threshold("file_size_bytes", "less_than", "Less than", Bytes(1024)),
                    Threshold(
                        "small_file_count",
                        "greater_than_or_equal",
                        "At least",
                        Count(2),
                    ),
                    Threshold(
                        "small_file_count_share",
                        "greater_than_or_equal",
                        "At least",
                        Ratio(1, 2),
                    ),
                ],
            ),
            Outcome::Overdue => (
                "critical",
                format!(
                    "The latest commit is {overdue_age} ms old, exceeding the configured cadence plus grace of 90000000 ms"
                ),
                "Review the table's expected cadence and grace",
                "Commit recency does not measure event-time freshness or ingestion delay",
                &[Threshold(
                    "commit_age_millis",
                    "greater_than",
                    "Greater than",
                    Duration(90_000_000),
                )],
            ),
            Outcome::Imbalanced => (
                "warning",
                "The largest partition contains 9000/10500 of the measured bytes".into(),
                "Compare partition volumes",
                "Only active-file identity partitions were assessed; no table changes were executed",
                &[
                    Threshold(
                        "largest_partition_byte_share",
                        "greater_than_or_equal",
                        "At least",
                        Ratio(3, 4),
                    ),
                    Threshold(
                        "observed_partition_count",
                        "greater_than_or_equal",
                        "At least",
                        Count(2),
                    ),
                ],
            ),
            _ => unreachable!("only three fixture checks have a finding"),
        };
    assert_eq!(finding["severity"], severity);
    assert!(
        finding["observation"]
            .as_str()
            .unwrap()
            .starts_with(&observation)
    );
    assert!(
        finding["recommendation"]
            .as_str()
            .unwrap()
            .starts_with(action)
    );
    assert!(html.contains(&observation));
    // The recency action contains an apostrophe escaped by the HTML renderer.
    assert!(html.contains(&action.replace('\'', "&#39;")));
    let limits = finding["limitations"].as_array().unwrap();
    assert!(limits.iter().any(|item| item == limit));
    assert_eq!(html.matches("<strong>Limitations</strong>").count(), 1);
    for limit in limits {
        assert!(html.contains(&format!("<li>{}</li>", limit.as_str().unwrap())));
    }
    let wire = finding["thresholds"].as_array().unwrap();
    assert_eq!(wire.len(), thresholds.len());
    assert!(html.contains("<caption>Policy thresholds</caption>"));
    for (actual, &Threshold(name, operator, label, value)) in wire.iter().zip(thresholds) {
        assert_eq!(
            actual,
            &json!({"metric": name, "comparison": operator, "value": value.wire()})
        );
        assert!(
            html.contains(&format!(
                "<th scope=\"row\"><code>{name}</code></th><td>{label}</td><td>{}</td>",
                value.label()
            )),
            "{name} threshold"
        );
    }
}

struct Threshold(&'static str, &'static str, &'static str, Metric);
