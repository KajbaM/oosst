# Tasks

## 1. Gate

- [x] 1.1 Add the test `nfr_perf_002_p50_has_the_margin_and_p95_has_none` and change the values of `nfr_perf_002_budgets_scale_with_the_calibration_factor` to the margin (NFR-PERF-002).
- [x] 1.2 Add `P50_MARGIN_PERCENT` = 15 to `xtask/src/bench.rs` and apply it to the p50 budget only.

## 2. Specification and documents

- [x] 2.1 Change NFR-PERF-002 in the delta spec.
- [x] 2.2 Give the margin and the reason in docs/08 §9 and docs/19 §2.7.
- [x] 2.3 Remove the NFR-PERF-002 entry from `openspec/GAPS.md`, and add a `CHANGELOG.md` line.
- [x] 2.4 Archive the change and delete its archive folder.
