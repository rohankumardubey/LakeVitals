//! Hand-calculated outcomes for the fixture in the POC validation guide.

pub struct Scenario {
    pub name: &'static str,
    pub tables: &'static [&'static str],
    pub exit: i32,
    pub status: &'static str,
    pub loaded: usize,
    pub passed: usize,
    pub not_assessed: usize,
    /// Ordered, zero-based table and check positions. Each has one finding.
    pub findings: &'static [(usize, usize)],
}

pub const SCENARIOS: &[Scenario] = &[
    Scenario {
        name: "healthy",
        tables: &["healthy"],
        exit: 0,
        status: "Selected checks completed",
        loaded: 1,
        passed: 3,
        not_assessed: 0,
        findings: &[],
    },
    Scenario {
        name: "findings",
        tables: &["fragmented", "overdue", "imbalanced"],
        exit: 1,
        status: "Findings reported",
        loaded: 3,
        passed: 6,
        not_assessed: 0,
        findings: &[(1, 1), (2, 2), (0, 0)],
    },
    Scenario {
        name: "mixed",
        tables: &[
            "healthy",
            "fragmented",
            "unsupported",
            "overdue",
            "empty",
            "imbalanced",
            "missing",
            "no-timestamp",
        ],
        exit: 3,
        status: "Incomplete assessment",
        loaded: 6,
        passed: 13,
        not_assessed: 2,
        findings: &[(3, 1), (5, 2), (1, 0)],
    },
];

pub struct Rule {
    pub id: &'static str,
    pub label: &'static str,
    pub policy: &'static str,
    pub revision: &'static str,
}

pub const RULES: [Rule; 3] = [
    Rule {
        id: "layout.small-files",
        label: "Small files",
        policy: "config.small-files",
        revision: "small-files/v1;cutoff=1024;min-count=2;basis=small_file_count_share;share=1/2;severity=Info",
    },
    Rule {
        id: "updates.recency",
        label: "Update recency",
        policy: "config.recency",
        revision: "recency/v1;cadence-ms=86400000;grace-ms=3600000;severity=Critical",
    },
    Rule {
        id: "layout.partitions",
        label: "Partition layout",
        policy: "config.partitions",
        revision: "partitions/v1;tiny-cutoff=1024;tiny-share=1/2;min-partitions=2;basis=largest_partition_byte_share;imbalance-share=3/4;severity=Warning",
    },
];

pub enum Table {
    Loaded(Loaded),
    Failed {
        code: &'static str,
        message: &'static str,
    },
}

pub struct Loaded {
    pub revision: &'static str,
    pub files: u64,
    pub bytes: u64,
    pub small_files: u64,
    pub small_bytes: u64,
    pub median_bytes: Option<u64>,
    pub largest_partition_bytes: u64,
    pub outcomes: [Outcome; 3],
}

#[derive(Clone, Copy)]
pub enum Outcome {
    Passed,
    Fragmented,
    Overdue,
    Imbalanced,
    NoCommitTimestamp,
    InsufficientPartitions,
}

pub fn table(alias: &str) -> Table {
    use Outcome::{
        Fragmented, Imbalanced, InsufficientPartitions, NoCommitTimestamp, Overdue, Passed,
    };

    let balanced = Loaded {
        revision: "1",
        files: 2,
        bytes: 10_000,
        small_files: 0,
        small_bytes: 0,
        median_bytes: Some(4_000),
        largest_partition_bytes: 6_000,
        outcomes: [Passed; 3],
    };
    let loaded = match alias {
        "healthy" => balanced,
        "overdue" => Loaded {
            outcomes: [Passed, Overdue, Passed],
            ..balanced
        },
        "no-timestamp" => Loaded {
            outcomes: [Passed, NoCommitTimestamp, Passed],
            ..balanced
        },
        "fragmented" => Loaded {
            revision: "2",
            files: 4,
            bytes: 5_600,
            small_files: 2,
            small_bytes: 800,
            median_bytes: Some(400),
            largest_partition_bytes: 2_800,
            outcomes: [Fragmented, Passed, Passed],
        },
        "imbalanced" => Loaded {
            bytes: 10_500,
            median_bytes: Some(1_500),
            largest_partition_bytes: 9_000,
            outcomes: [Passed, Passed, Imbalanced],
            ..balanced
        },
        "empty" => Loaded {
            files: 0,
            bytes: 0,
            small_files: 0,
            small_bytes: 0,
            median_bytes: None,
            largest_partition_bytes: 0,
            outcomes: [Passed, Passed, InsufficientPartitions],
            ..balanced
        },
        "unsupported" => {
            return Table::Failed {
                code: "unsupported_feature",
                message: "The source uses an unsupported table feature.",
            };
        }
        "missing" => {
            return Table::Failed {
                code: "not_found",
                message: "The source table could not be found.",
            };
        }
        _ => panic!("No hand-specified expectation for {alias}"),
    };
    Table::Loaded(loaded)
}
