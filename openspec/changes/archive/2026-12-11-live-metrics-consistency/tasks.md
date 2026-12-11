# Tasks

Two pull requests in a stack: group 1, then group 2.

## 1. One previous-shot rule (design D2)

- [x] 1.1 Write the test `fr_met_002_previous_shot_is_the_latest_counted_shot` in the core first (a deleted and an excluded shot before the shot are not the previous shot; no shot before gives `None`). Then add `oosst_core::metrics::previous_shot_us`. Verify: `cargo test -p oosst-core metrics` passes.
- [x] 1.2 Write the test `fr_met_002_fr_data_007_interval_after_a_deleted_shot` first (live, `session_metrics` and the recompute job give the same `interval_s` for the shot after a deleted shot). Then use the core rule in `previous_shot_us` of the actor, in `history/recompute.rs` and in `HistoryStore::session_metrics` and the shot read. Verify: the test, the history tests and the recompute tests pass.
- [x] 1.3 Add Q-MET-5 to docs/21 and the rule to docs/11 §2. Verify: `cargo xtask links` passes.

## 2. Live metrics from the stored session (design D1)

- [x] 2.1 Write the test `fr_met_002_fr_cal_014_live_metrics_after_a_correction` first: after a session correction and a full write, the live metric values of the moved shots equal `session_metrics`, and the clients get a `shot.metrics_patch`. Then add `HistoryWriter::shot_metrics`, the changed-shot marks and the job command. Verify: the test passes.
- [x] 2.2 Write the test `fr_met_002_live_metrics_of_a_promoted_shot` first. Then mark the promoted shot. Verify: the test passes.
- [x] 2.3 Write the test `fr_met_002_live_interval_after_a_shot_edit` first (a delete of shot 5 after shot 6: the live `interval_s` of shot 6 equals `session_metrics`). Then mark the next counted shot after a shot edit. Verify: the test passes.
- [x] 2.4 Write the test `fr_met_002_metrics_result_of_an_old_revision_is_not_applied` first. Verify: it passes.
- [x] 2.5 Remove the `#[ignore]` of `nfr_rel_002_fr_met_002_live_metrics_equal_a_recompute` (`shot-work-flat` task 2.1), and make it wait for the jobs. Verify: it passes.
- [x] 2.6 Run `cargo xtask ci`, `npm --prefix web test`, the e2e tests of the live session and History, and the Windows clippy. Verify: all pass, except the flakes that `openspec/GAPS.md` lists.

## Task notes

### 2.6 Gates (2026-12-11)

`cargo xtask ci`, `cargo xtask web` (316 vitest tests), the full e2e suite (177 passed, 1 skipped) and the Windows clippy pass on this branch.
