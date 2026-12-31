use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::{Value, json};

use super::delta::{DeltaFixture, add};

#[derive(Clone, Copy)]
pub struct Timestamps {
    pub recent: i64,
    pub overdue: i64,
}

pub fn create_tables(root: &Path) -> Timestamps {
    let now = i64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis(),
    )
    .unwrap();
    let timestamps = Timestamps {
        recent: now - 3_600_000,
        overdue: now - 7 * 86_400_000,
    };
    fs::create_dir(root).unwrap();
    let balanced = [
        file("east/one.parquet", "east", 4_000),
        file("west/one.parquet", "west", 6_000),
    ];
    for (name, timestamp) in [
        ("healthy", Some(timestamps.recent)),
        ("overdue", Some(timestamps.overdue)),
        ("no-timestamp", None),
    ] {
        let mut actions = balanced.to_vec();
        if let Some(timestamp) = timestamp {
            actions.push(commit_time(timestamp));
        }
        write_table(root, name, &actions);
    }
    write_table(root, "empty", &[commit_time(timestamps.recent)]);
    write_table(
        root,
        "imbalanced",
        &[
            file("east/large.parquet", "east", 9_000),
            file("west/small.parquet", "west", 1_500),
            commit_time(timestamps.recent),
        ],
    );
    write_fragmented(root, timestamps.recent);

    let unsupported = DeltaFixture::with_writer_version(&["region"], 4);
    move_log(root, "unsupported", &unsupported);
    timestamps
}

fn write_fragmented(root: &Path, timestamp: i64) {
    let fixture = DeltaFixture::new(&["region"]);
    fixture.write_commit(
        1,
        &[
            file("east/small.parquet", "east", 400),
            file("east/large.parquet", "east", 2_400),
            file("west/large.parquet", "west", 2_400),
            file("west/retired.parquet", "west", 8_000),
        ],
    );
    fixture.checkpoint();
    let log = fixture.path().join("_delta_log");
    assert!(
        log.join("00000000000000000001.checkpoint.parquet")
            .is_file()
    );
    for version in [0, 1] {
        fs::remove_file(log.join(format!("{version:020}.json"))).unwrap();
    }
    fixture.write_commit(
        2,
        &[
            json!({"remove": {"path": "west/retired.parquet", "deletionTimestamp": timestamp, "dataChange": true}}),
            file("west/small.parquet", "west", 400),
            commit_time(timestamp),
        ],
    );
    move_log(root, "fragmented", &fixture);
}

fn write_table(root: &Path, name: &str, actions: &[Value]) {
    let fixture = DeltaFixture::new(&["region"]);
    fixture.write_commit(1, actions);
    move_log(root, name, &fixture);
}

fn move_log(root: &Path, name: &str, fixture: &DeltaFixture) {
    let table = root.join(name);
    fs::create_dir(&table).unwrap();
    fs::rename(fixture.path().join("_delta_log"), table.join("_delta_log")).unwrap();
}

fn file(path: &str, region: &str, bytes: i64) -> Value {
    add(path, bytes, json!({"region": region}), None)
}

fn commit_time(timestamp: i64) -> Value {
    json!({"commitInfo": {"timestamp": timestamp}})
}

#[derive(Debug, PartialEq, Eq)]
pub enum Entry {
    Directory,
    File(Vec<u8>),
}

pub fn tree(root: &Path) -> BTreeMap<PathBuf, Entry> {
    let mut entries = BTreeMap::new();
    collect(root, root, &mut entries);
    entries
}

fn collect(root: &Path, folder: &Path, entries: &mut BTreeMap<PathBuf, Entry>) {
    for entry in fs::read_dir(folder).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        let relative = path.strip_prefix(root).unwrap().to_owned();
        let kind = entry.file_type().unwrap();
        if kind.is_dir() {
            entries.insert(relative, Entry::Directory);
            collect(root, &path, entries);
        } else {
            assert!(
                kind.is_file(),
                "Unexpected fixture entry at {}",
                path.display()
            );
            entries.insert(relative, Entry::File(fs::read(path).unwrap()));
        }
    }
}
