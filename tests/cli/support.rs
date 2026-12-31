use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use lakevitals::report::JsonReport;
use serde_json::{Value, json};

const LOG: &str = "_delta_log";
const BASE: &str = "00000000000000000000.json";
const NEXT: &str = "00000000000000000001.json";
const FIRST_COMMIT: &str =
    include_str!("../fixtures/delta/minimal/_delta_log/00000000000000000000.json");
const SECOND_COMMIT: &str =
    include_str!("../fixtures/delta/minimal/_delta_log/00000000000000000001.json");

pub struct Fixture {
    directory: tempfile::TempDir,
}

impl Fixture {
    pub fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        for folder in ["config", "reports"] {
            fs::create_dir(directory.path().join(folder)).unwrap();
        }
        let result = Self { directory };
        result.add_table("table");
        result
    }

    pub fn path(&self, relative: &str) -> PathBuf {
        self.directory.path().join(relative)
    }

    pub fn add_table(&self, relative: &str) {
        let log = self.path(relative).join(LOG);
        fs::create_dir_all(&log).unwrap();
        fs::write(log.join(BASE), FIRST_COMMIT).unwrap();
        fs::write(log.join(NEXT), SECOND_COMMIT).unwrap();
    }

    pub fn unsupported(&self, relative: &str) {
        self.add_table(relative);
        let protocol = json!({"protocol": {
            "minReaderVersion": 3, "minWriterVersion": 7,
            "readerFeatures": ["notSupportedByAnyReader"],
            "writerFeatures": ["notSupportedByAnyReader"],
        }});
        fs::write(
            self.path(relative).join(LOG).join(NEXT),
            format!("{protocol}\n"),
        )
        .unwrap();
    }

    pub fn config(&self) -> Value {
        let mut sample: Value =
            serde_json::from_str(include_str!("../../lakevitals.example.json")).unwrap();
        sample["tables"][0]["path"] = json!("../table");
        sample["output"]["json"] = json!("../reports/result.json");
        sample["output"]["html"] = json!("../reports/result.html");
        sample
    }

    pub fn write_config(&self, config: &Value) {
        fs::write(self.path("config/scan.json"), config.to_string()).unwrap();
    }

    pub fn command(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_lakevitals"))
            .current_dir(self.directory.path())
            .args(args)
            .output()
            .unwrap()
    }

    pub fn scan(&self, options: &[&str]) -> Output {
        let mut args = vec!["scan", "--config", "config/scan.json"];
        args.extend_from_slice(options);
        self.command(&args)
    }

    pub fn report(&self, path: &str) -> Value {
        let text = fs::read_to_string(self.path(path)).unwrap();
        JsonReport::from_json(&text).expect("scan must write a valid versioned report");
        serde_json::from_str(&text).unwrap()
    }

    pub fn assert_table_unchanged(&self) {
        let table = self.path("table");
        assert_eq!(names(&table), [LOG]);
        let log = table.join(LOG);
        assert_eq!(names(&log), [BASE, NEXT]);
        assert_eq!(fs::read_to_string(log.join(BASE)).unwrap(), FIRST_COMMIT);
        assert_eq!(fs::read_to_string(log.join(NEXT)).unwrap(), SECOND_COMMIT);
    }
}

pub fn names(directory: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

pub fn code(output: &Output, expected: i32) {
    assert_eq!(
        output.status.code(),
        Some(expected),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
}
