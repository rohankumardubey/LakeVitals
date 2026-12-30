use std::{fs, path::Path};

use lakevitals::checks::small_files::evaluate_small_files;
use lakevitals::config::{ConfigError, ScanConfig, TableSource};
use lakevitals::model::CheckOutcome;
use serde_json::{Value, json};

#[path = "support/metadata.rs"]
mod metadata;

const SAMPLE: &str = include_str!("../lakevitals.example.json");

fn base() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn sample() -> Value {
    serde_json::from_str(SAMPLE).unwrap()
}

fn parse(value: &Value) -> Result<ScanConfig, ConfigError> {
    ScanConfig::from_json(&value.to_string(), base())
}

#[test]
fn sample_round_trips_into_policies_the_library_can_evaluate() {
    let config = ScanConfig::load(base().join("lakevitals.example.json")).unwrap();
    assert_eq!(config.tables()[0].id(), "demo");
    assert_eq!(
        config.tables()[0].source(),
        &TableSource::LocalDelta {
            path: base().join("tests/fixtures/delta/minimal"),
        }
    );
    assert_eq!(
        config.output().json_path(),
        Some(base().join("reports/demo.json").as_path())
    );
    assert_eq!(
        config.output().html_path(),
        Some(base().join("reports/demo.html").as_path())
    );

    let rule = config.rules().small_files().unwrap();
    let result = evaluate_small_files(&metadata::snapshot(&[128, 1_048_576]), rule).unwrap();
    assert_eq!(result.assessment.outcome(), &CheckOutcome::Findings);
    assert_eq!(result.assessment.context(), &rule.context());
    assert_eq!(
        config.rules().recency().unwrap().maximum_age_millis(),
        Some(1_200)
    );
    assert_eq!(
        config
            .rules()
            .partitions()
            .unwrap()
            .minimum_partitions()
            .get(),
        2
    );

    let encoded = config.to_json().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    assert_eq!(
        ScanConfig::from_json(&encoded, elsewhere.path()).unwrap(),
        config
    );
}

#[test]
fn missing_rule_sections_and_outputs_are_explicitly_disabled() {
    let mut value = sample();
    value["rules"].as_object_mut().unwrap().remove("recency");
    value["rules"].as_object_mut().unwrap().remove("partitions");
    value.as_object_mut().unwrap().remove("output");
    let config = parse(&value).unwrap();
    assert!(config.rules().small_files().is_some());
    assert!(config.rules().recency().is_none());
    assert!(config.rules().partitions().is_none());
    assert_eq!(config.output().json_path(), None);
    assert_eq!(config.output().html_path(), None);
    value["rules"] = json!({});
    assert!(matches!(
        parse(&value),
        Err(ConfigError::Invalid { field: "rules", .. })
    ));
}

#[test]
fn policy_context_uses_effective_values_not_ratio_spelling_or_formatting() {
    let original = parse(&sample()).unwrap();
    let mut value = sample();
    value["rules"]["small_files"]["minimum_share"] = json!({"numerator": 2, "denominator": 4});
    value["rules"]["partitions"]["minimum_imbalance_share"] =
        json!({"numerator": 6, "denominator": 8});
    value["output"]["json"] = json!("elsewhere/report.json");
    let equivalent = parse(&value).unwrap();
    assert_eq!(
        original.rules().small_files().unwrap().context(),
        equivalent.rules().small_files().unwrap().context()
    );
    assert_eq!(
        original.rules().partitions().unwrap().context(),
        equivalent.rules().partitions().unwrap().context()
    );
    assert_eq!(
        original.rules().recency().unwrap().context(),
        equivalent.rules().recency().unwrap().context()
    );

    value["rules"]["small_files"]["basis"] = json!("bytes");
    value["rules"]["recency"]["grace_millis"] = json!(201);
    value["rules"]["partitions"]["minimum_partitions"] = json!(3);
    let changed = parse(&value).unwrap();
    assert_ne!(
        original.rules().small_files().unwrap().context(),
        changed.rules().small_files().unwrap().context()
    );
    assert_ne!(
        original.rules().recency().unwrap().context(),
        changed.rules().recency().unwrap().context()
    );
    assert_ne!(
        original.rules().partitions().unwrap().context(),
        changed.rules().partitions().unwrap().context()
    );
}

#[test]
fn malformed_syntax_shapes_and_unsupported_schema_are_rejected() {
    for (input, invalid_data) in [("{", false), ("[1]", true), ("{}{}", true)] {
        assert!(
            matches!(ScanConfig::from_json(input, base()), Err(ConfigError::Json { invalid_data: actual, .. }) if actual == invalid_data)
        );
    }
    let trailing = format!("{SAMPLE} {{}}");
    assert!(matches!(
        ScanConfig::from_json(&trailing, base()),
        Err(ConfigError::Json {
            invalid_data: false,
            ..
        })
    ));
    let mut value = sample();
    value["version"] = json!(200);
    value["unknown_future_field"] = json!(true);
    assert_eq!(parse(&value), Err(ConfigError::UnsupportedVersion));
    let duplicated = SAMPLE.replace("\"version\": 1,", "\"version\": 1, \"version\": 1,");
    assert!(matches!(
        ScanConfig::from_json(&duplicated, base()),
        Err(ConfigError::Json {
            invalid_data: true,
            ..
        })
    ));
    let duplicated = SAMPLE.replace(
        "\"cutoff_bytes\": 1024,",
        "\"cutoff_bytes\": 1024, \"cutoff_bytes\": 1,",
    );
    assert!(matches!(
        ScanConfig::from_json(&duplicated, base()),
        Err(ConfigError::Json {
            invalid_data: true,
            ..
        })
    ));
    let duplicated = SAMPLE.replace(
        "\"id\": \"demo\",",
        "\"id\": \"demo\", \"id\": \"also-demo\",",
    );
    assert!(matches!(
        ScanConfig::from_json(&duplicated, base()),
        Err(ConfigError::Json {
            invalid_data: true,
            ..
        })
    ));

    for (pointer, replacement) in [
        ("/version", json!("1")),
        ("/tables/0", json!(["local_delta", "demo", "table"])),
        ("/rules", json!([null, null, null])),
        ("/rules/small_files", json!(null)),
        (
            "/rules/small_files",
            json!([1024, 1, "files", {"numerator": 1, "denominator": 2}, "warning"]),
        ),
        ("/rules/small_files/minimum_share", json!([1, 2])),
        ("/rules/small_files/cutoff_bytes", json!(-1)),
        ("/rules/small_files/basis", json!({"files": null})),
        ("/rules/recency/severity", json!("fatal")),
        ("/rules/recency/severity", json!({"warning": null})),
        ("/output", json!(["first.json", "second.html"])),
        ("/output/json", json!(null)),
    ] {
        let mut value = sample();
        *value.pointer_mut(pointer).unwrap() = replacement;
        assert!(
            matches!(
                parse(&value),
                Err(ConfigError::Json {
                    invalid_data: true,
                    ..
                })
            ),
            "{pointer}"
        );
    }
    let mut value = sample();
    value["rules"]["small_files"]
        .as_object_mut()
        .unwrap()
        .remove("cutoff_bytes");
    assert!(matches!(
        parse(&value),
        Err(ConfigError::Json {
            invalid_data: true,
            ..
        })
    ));
}

#[test]
fn policy_bounds_are_diagnosed_with_field_names() {
    for (pointer, value, field) in [
        (
            "/rules/small_files/cutoff_bytes",
            0,
            "rules.small_files.cutoff_bytes",
        ),
        (
            "/rules/small_files/minimum_small_files",
            0,
            "rules.small_files.minimum_small_files",
        ),
        (
            "/rules/small_files/minimum_share/denominator",
            0,
            "rules.small_files.minimum_share.denominator",
        ),
        (
            "/rules/small_files/minimum_share/numerator",
            3,
            "rules.small_files.minimum_share",
        ),
        (
            "/rules/recency/expected_cadence_millis",
            0,
            "rules.recency.expected_cadence_millis",
        ),
        (
            "/rules/recency/expected_cadence_millis",
            u64::MAX,
            "rules.recency",
        ),
        (
            "/rules/partitions/minimum_partitions",
            1,
            "rules.partitions.minimum_partitions",
        ),
        (
            "/rules/partitions/minimum_imbalance_share/numerator",
            0,
            "rules.partitions.minimum_imbalance_share",
        ),
        (
            "/rules/partitions/minimum_tiny_share/numerator",
            3,
            "rules.partitions.minimum_tiny_share",
        ),
    ] {
        let mut config = sample();
        *config.pointer_mut(pointer).unwrap() = json!(value);
        assert!(
            matches!(parse(&config), Err(ConfigError::Invalid { field: actual, .. }) if actual == field)
        );
    }
    let mut value = sample();
    value["rules"]["small_files"]["cutoff_bytes"] = json!(u64::MAX);
    assert_eq!(
        parse(&value)
            .unwrap()
            .rules()
            .small_files()
            .unwrap()
            .cutoff_bytes()
            .get(),
        u64::MAX
    );
}

#[test]
fn local_paths_are_resolved_without_source_or_output_access() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("scan.json");
    let mut value = sample();
    value["tables"][0]["path"] = json!("missing/../missing-table");
    fs::write(&file, value.to_string()).unwrap();
    let loaded = ScanConfig::load(&file).unwrap();
    assert_eq!(
        loaded.tables()[0].source(),
        &TableSource::LocalDelta {
            path: root.path().join("missing-table")
        }
    );
    assert!(!root.path().join("missing-table").exists());
    assert!(!root.path().join("reports").exists());
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
    assert!(matches!(
        ScanConfig::load(root.path().join("private-path")),
        Err(ConfigError::Read(_))
    ));
    assert!(matches!(
        ScanConfig::from_json(SAMPLE, Path::new("relative")),
        Err(ConfigError::Invalid {
            field: "base directory",
            ..
        })
    ));
}

#[test]
fn duplicate_tables_and_invalid_destinations_fail_explicitly() {
    let mut value = sample();
    value["tables"]
        .as_array_mut()
        .unwrap()
        .push(json!({"source": "local_delta", "id": "demo", "path": "other"}));
    assert!(matches!(
        parse(&value),
        Err(ConfigError::Invalid {
            field: "id",
            entry: Some(1),
            ..
        })
    ));
    value["tables"][1] = json!({"source": "local_delta", "id": "other", "path": base().join("tests/fixtures/delta/../delta/minimal/.")});
    assert!(matches!(
        parse(&value),
        Err(ConfigError::Invalid {
            field: "path",
            entry: Some(1),
            ..
        })
    ));
    value["tables"].as_array_mut().unwrap().pop();

    for path in [
        " ",
        "s3://bucket/table",
        "file:/tmp/table",
        "table\0name",
        "table\nname",
    ] {
        value["tables"][0]["path"] = json!(path);
        assert!(matches!(
            parse(&value),
            Err(ConfigError::Invalid {
                field: "path",
                entry: Some(0),
                ..
            })
        ));
    }
    let mut value = sample();
    for output in [
        "reports/demo.json/inside.html",
        "reports/../reports/demo.json",
    ] {
        value["output"]["html"] = json!(output);
        assert!(matches!(
            parse(&value),
            Err(ConfigError::Invalid {
                field: "output",
                ..
            })
        ));
    }
    for output in [
        "tests/fixtures/delta/minimal/_delta_log/report.html",
        "reports/",
        "reports/..",
    ] {
        value["output"]["html"] = json!(output);
        assert!(matches!(
            parse(&value),
            Err(ConfigError::Invalid {
                field: "output.html",
                ..
            })
        ));
    }
    value["tables"] = json!([]);
    assert!(matches!(
        parse(&value),
        Err(ConfigError::Invalid {
            field: "tables",
            ..
        })
    ));
}

#[test]
fn errors_do_not_echo_secret_like_input_even_in_debug_or_error_sources() {
    const SECRET: &str = "do-not-echo-synthetic-token";
    for pointer in [
        "/",
        "/rules",
        "/tables/0",
        "/output",
        "/rules/small_files/minimum_share",
    ] {
        let mut value = sample();
        let object = if pointer == "/" {
            &mut value
        } else {
            value.pointer_mut(pointer).unwrap()
        };
        object
            .as_object_mut()
            .unwrap()
            .insert(SECRET.into(), json!(SECRET));
        assert_sanitized(parse(&value).unwrap_err(), SECRET);
    }
    for (pointer, value) in [
        ("/tables/0/source", json!(SECRET)),
        ("/tables/0/id", json!(format!("{SECRET}!"))),
        (
            "/tables/0/path",
            json!(format!("https://example.invalid/{SECRET}")),
        ),
        ("/rules/recency/expected_cadence_millis", json!(SECRET)),
    ] {
        let mut config = sample();
        *config.pointer_mut(pointer).unwrap() = value;
        assert_sanitized(parse(&config).unwrap_err(), SECRET);
    }
}

fn assert_sanitized(error: ConfigError, secret: &str) {
    assert!(!error.to_string().contains(secret));
    assert!(!format!("{error:?}").contains(secret));
    assert!(std::error::Error::source(&error).is_none());
}
