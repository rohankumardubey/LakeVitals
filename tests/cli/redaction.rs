use std::fs;

use serde_json::{Value, json};

use super::support::{Fixture, code};

const BASE_COMMIT: &str = "_delta_log/00000000000000000000.json";
const NEXT_COMMIT: &str = "_delta_log/00000000000000000001.json";
const OPAQUE_ID: &str = "opaque-fixture-credential";
const SYNTHETIC_TOKEN: &str = "synthetic-token-do-not-print";
const PRIVATE_PATH: &str = "private-path-fixture";
const MALFORMED_VALUE: &str = "nested-delta-parser-detail";

#[test]
fn metadata_and_source_failures_use_public_aliases_and_preserve_measurements() {
    let fixture = Fixture::new();
    let mut config = fixture.config();
    config["tables"][0]["id"] = json!("public-orders");
    fixture.write_config(&config);
    code(&fixture.scan(&["--format", "both"]), 1);
    let baseline = fixture.report("reports/result.json");

    let commit = fixture.path(&format!("table/{BASE_COMMIT}"));
    let original = fs::read_to_string(&commit).unwrap();
    let token_url = format!("https://example.invalid/path?token={SYNTHETIC_TOKEN}");
    let contents: String = original
        .lines()
        .map(|line| {
            let mut action: Value = serde_json::from_str(line).unwrap();
            if let Some(metadata) = action.get_mut("metaData") {
                metadata["id"] = json!(OPAQUE_ID);
                metadata["name"] = json!("Orders 東京");
                metadata["description"] = json!(format!(
                    "</style><img onerror=\"probe\">{token_url}\x1b[31m\u{202e}"
                ));
            }
            if let Some(info) = action.get_mut("commitInfo") {
                info["userMetadata"] = json!(token_url);
            }
            format!("{action}\n")
        })
        .collect();
    fs::write(commit, contents).unwrap();
    fixture.add_table(PRIVATE_PATH);
    let invalid_protocol = json!({"protocol": {
        "minReaderVersion": MALFORMED_VALUE, "minWriterVersion": 2
    }});
    fs::write(
        fixture.path(&format!("{PRIVATE_PATH}/{NEXT_COMMIT}")),
        format!("{invalid_protocol}\n"),
    )
    .unwrap();
    config["tables"].as_array_mut().unwrap().push(json!({
        "id": "public-archive", "source": "local_delta", "path": format!("../{PRIVATE_PATH}")
    }));
    fixture.write_config(&config);

    let output = fixture.scan(&["--format", "both", "--overwrite"]);
    code(&output, 3);
    let html = fs::read_to_string(fixture.path("reports/result.html")).unwrap();
    let json = fs::read_to_string(fixture.path("reports/result.json")).unwrap();
    let stdout = std::str::from_utf8(&output.stdout).unwrap();
    let stderr = std::str::from_utf8(&output.stderr).unwrap();
    for text in [&html, &json, stdout, stderr] {
        for marker in [OPAQUE_ID, SYNTHETIC_TOKEN, PRIVATE_PATH, MALFORMED_VALUE] {
            assert!(!text.contains(marker), "unexpected disclosure of {marker}");
        }
        assert!(!text.contains(['\x1b', '\u{009b}', '\u{202e}']));
    }
    let actual = fixture.report("reports/result.json");
    assert_eq!(actual["tables"][0]["identity"]["table_id"], "public-orders");
    assert_eq!(
        actual["tables"][1]["identity"]["table_id"],
        "public-archive"
    );
    assert_eq!(actual["tables"][1]["error"], "invalid_table");
    for check in [0, 2] {
        assert_eq!(
            actual["tables"][0]["checks"][check],
            baseline["tables"][0]["checks"][check]
        );
    }
    assert_eq!(actual["summary"]["checks"]["skipped_source_failure"], "3");
    assert!(html.contains("public-orders"));
    assert!(html.contains("public-archive"));
    assert!(html.contains("The source metadata is invalid or incomplete."));
    assert!(html.contains("1<span> / 2 requested</span>"));
    assert!(stdout.contains("Tables loaded: 1/2. Checks completed: 3/6. Findings: 4."));
    assert!(
        stderr.contains("Table 2 (public-archive): The source metadata is invalid or incomplete.")
    );
}

#[test]
fn invalid_config_values_do_not_reach_diagnostics() {
    let fixture = Fixture::new();
    let mut config = fixture.config();
    let untrusted = format!("https://example.invalid/?token={SYNTHETIC_TOKEN}\x1b[31m\u{202e}");
    for pointer in ["/tables/0/id", "/tables/0/path", "/rules/small_files/basis"] {
        let mut invalid = config.clone();
        *invalid.pointer_mut(pointer).unwrap() = json!(untrusted);
        fixture.write_config(&invalid);
        let output = fixture.scan(&["--format", "both"]);
        code(&output, 2);
        assert!(output.stdout.is_empty());
        let stderr = std::str::from_utf8(&output.stderr).unwrap();
        assert!(!stderr.contains(SYNTHETIC_TOKEN));
        assert!(!stderr.contains(['\x1b', '\u{202e}']));
    }
    config["tables"][0]["id"] = json!("a".repeat(257));
    fixture.write_config(&config);
    let output = fixture.scan(&[]);
    code(&output, 2);
    assert!(
        std::str::from_utf8(&output.stderr)
            .unwrap()
            .contains("at most 256 ASCII characters")
    );
    assert!(!fixture.path("reports/result.json").exists());
    assert!(!fixture.path("reports/result.html").exists());
}
