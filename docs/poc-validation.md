# POC acceptance validation

Run the end-to-end acceptance test from the repository root.

```sh
LAKEVITALS_KEEP_POC=1 cargo test --locked --test poc_acceptance -- --nocapture
```

The test builds synthetic local Delta logs and runs the compiled scan command
three times. It checks JSON, HTML, and terminal results against expectations
derived from the fixture arithmetic. With `LAKEVITALS_KEEP_POC=1`, the test prints
the retained temporary directory. Each of its `healthy`, `findings`, and `mixed`
subdirectories contains `scan.json`, `report.json`, and `report.html`. Open the
HTML file directly in a browser. Test runs without that variable clean up after
themselves, including the default CI run.

## Fixture and policy

The small-file policy flags at least two files smaller than 1,024 bytes when
they account for at least half the file count. Recency allows 24 hours plus
one hour of grace. Partition layout requires two groups, checks for tiny groups
below 1,024 bytes, and flags a largest group holding at least three quarters
of measured bytes. The fixture fixes the healthy and overdue timestamps at one
hour and seven days before setup. Expected ages use the scan's published
assessment timestamp minus the timestamp written in the log.

| Table | Revision and independent evidence | Expected checks in order |
| --- | --- | --- |
| `healthy` | Rev. 1 with 4,000 and 6,000 bytes in separate groups. Total 10,000 bytes, zero small files, largest group 6,000/10,000. Recent commit. | Passed, passed, passed |
| `fragmented` | Rev. 2 starts from the rev. 1 classic checkpoint and replays the tail. The tail removes an 8,000-byte file and adds a 400-byte file. Active sizes are 400, 400, 2,400 and 2,400. Total 5,600 bytes, 2/4 small files and two balanced 2,800-byte groups. Recent tail commit. | Finding, passed, passed |
| `overdue` | Rev. 1 with the same 10,000-byte layout as `healthy`. The latest commit is about seven days old and exceeds the 90,000,000 ms allowance. | Passed, finding, passed |
| `empty` | Rev. 1 with a recent commit and a known-empty inventory. Zero files and bytes, undefined file shares, zero observed groups. | Passed, passed, not assessed |
| `imbalanced` | Rev. 1 with 9,000 and 1,500 bytes in separate groups, a largest-group share of 9,000/10,500, and a recent commit. | Passed, passed, finding |
| `no-timestamp` | Rev. 1 with the same layout as `healthy`. The older rev. 0 commit has a timestamp, but rev. 1 has none. | Passed, not assessed, passed |
| `unsupported` | Writer protocol version 4 is outside LakeVitals' local reader support. | Three checks skipped |
| `missing` | There is no source directory for this alias. | Three checks skipped |

The checkpoint case removes both original JSON commits before the scan. The
test compares each source tree's directory entries and file bytes before and
after every run. The fixtures contain metadata only and require no data files
or external services.

## Acceptance results

| Run | Exit | Tables loaded | Checks completed | Findings | Not assessed | Skipped |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Healthy | 0 | 1/1 | 3/3 | 0 | 0 | 0 |
| Findings | 1 | 3/3 | 9/9 | 3 | 0 | 0 |
| Mixed | 3 | 6/8 | 16/24 | 3 | 2 | 6 |

Both reports prioritize overdue recency, partition concentration, then small
files by critical, warning, and info severity. The test verifies each finding's
table revision, rule and policy revision, decisive evidence, thresholds, and
limitations. It also checks the HTML drill-down targets and coverage labels.
The mixed run retains its findings and displays incomplete coverage.

This validates explicit local Parquet Delta tables within the supported protocol
versions and synthetic fixture sizes. The missing-source case is portable across
permission setups. See the [scan guide](scan.md) for normal command usage and all
exit codes.
