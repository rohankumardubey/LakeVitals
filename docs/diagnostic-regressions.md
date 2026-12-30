# Diagnostic regression matrix

The cross-rule suite runs the three built-in policies over synthetic normalized
snapshots at a fixed assessment time. It exercises the public runner, which
calls the same policy evaluators used by the standalone examples. The suite
requires no table files, credentials, or network access.

```sh
cargo test --locked --offline --test cross_rule
```

| State | Cross-rule regression | Focused rule coverage |
| --- | --- | --- |
| Healthy controls and exact thresholds | [`selected_rules_agree_with_independent_measurements_at_policy_boundaries`](../tests/cross_rule/boundaries.rs) checks one small file out of four, one tiny partition out of three, largest partition file share of two out of four, and the 1,200 ms recency deadline. A neighboring snapshot passes all rules, then crosses the deadline by 1 ms. | [Small-file cutoff and share](../tests/small_files/evaluation.rs), [recency deadline](../tests/recency/evaluation.rs), [partition cutoff and concentration](../tests/partitions/evaluation.rs) |
| Empty inventory and zero denominators | [`empty_zero_and_unavailable_inventories_keep_distinct_coverage`](../tests/cross_rule/boundaries.rs) distinguishes an empty table, a two-partition zero-byte table, and an inaccessible inventory while recency remains evaluable. | [Empty and zero-byte file populations](../tests/small_files/evaluation.rs), [recency on an empty table](../tests/recency/evaluation.rs), [empty and zero-byte partitions](../tests/partitions/evaluation.rs) |
| Unavailable reasons and optional evidence | [`unavailable_inputs_stop_only_the_rules_that_need_them`](../tests/cross_rule/coverage.rs) varies missing, unsupported, inaccessible and uncollected inputs. It checks which rules still pass and which keep the original typed reason. | [Small-file inventory reasons](../tests/small_files/evaluation.rs), [commit availability reasons](../tests/recency/evaluation.rs), [partition declarations and inventories](../tests/partitions/profile.rs) |
| Missing size and partial inventory | [`missing_size_and_partial_inventory_preserve_measured_subset_and_overdue_evidence`](../tests/cross_rule/coverage.rs) checks that layout measurements stay partial at three sized files and 301 measured bytes. The same run keeps the overdue commit finding. | [Incomplete file sizes](../tests/small_files/profile.rs), [incomplete partition sizes and keys](../tests/partitions/profile.rs) |
| Partial commit evidence | [`partial_commit_retains_its_reason_and_provenance_alongside_complete_layout_findings`](../tests/cross_rule/coverage.rs) checks that the partial timestamp keeps its source and reason. Both unrelated layout findings survive. | [Partial commit timestamps](../tests/recency/evaluation.rs) |
| Duplicate paths, repeated table identity and arithmetic limits | [`repeated_table_identity_keeps_revisions_and_rule_failures_independent`](../tests/cross_rule/failures.rs) keeps all three requested revisions, measures the largest valid byte total, and rejects overflow and duplicate paths as local layout errors. Recency retains its own findings or unavailable reason. | [Duplicate inventory paths and overflow](../tests/small_files/profile.rs), [exact epoch limits](../tests/recency/evaluation.rs), [partition key grouping, duplicates and overflow](../tests/partitions/profile.rs) |

During review, a useful mutation should compile and fail a specific assertion.
The boundary regression detects an inclusive overdue deadline or tiny-byte
cutoff. The missing-size regression detects zero substituted for an unknown file
size. Restore any temporary changes and rerun the normal Rust checks.
