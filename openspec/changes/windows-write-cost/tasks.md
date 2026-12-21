# Tasks

## 1. Tests first

- [x] 1.1 Write `nfr_rel_002_diagnostics_show_write_phases` (`session_actor/tests_flush.rs`): after full writes and a light write, `history.write_phases_us` has `statements`, `commit` and `checkpoint` with values, and each phase is not larger than `write_us.max_us`. Verify: the test fails before 2.1 and passes after it.
- [x] 1.2 Write `nfr_rel_002_wal_hook_checkpoints_at_1000_pages` (`history/write_cost.rs`): saves that write more than 1000 WAL pages make `history.checkpoints.count` at least 1, `last_checkpointed_pages` equal to `last_wal_pages` without readers, and `wal_pages` after the next commit fewer than 1000. Verify: the test fails before 2.2 and passes after it.
- [x] 1.3 Write `nfr_rel_001_no_code_sets_the_autocheckpoint_pragma` (`history/write_cost.rs`): the source files of `history/` do not contain `wal_autocheckpoint` (the pragma replaces the hook, design D2). Verify: the test passes.

## 2. Station

- [x] 2.1 `history/mod.rs`: `save` and `save_light` record the start of the commit; the writer thread records `statements`, `commit` and `checkpoint` in three `WindowMax` values of `HistoryStats` (design D1). `HistoryStats::snapshot` shows `write_phases_us`. Verify: 1.1 passes.
- [x] 2.2 `Cargo.toml` of `oosst-station`: add the `rusqlite` feature `hooks`. `HistoryStore::open`: after `schema::migrate`, install the WAL hook of design D2 (passive checkpoint at 1000 pages or more, timed). `HistoryStats::snapshot` shows `checkpoints` (`count`, `last_wal_pages`, `last_checkpointed_pages`, `wal_pages`). Verify: 1.2 passes and the History tests pass.
- [x] 2.3 `HistoryStore::open`, `#[cfg(test)]` only: `OOSST_TEST_HISTORY_SYNCHRONOUS` (`FULL` or `NORMAL`) sets `synchronous` of the writer connection; another value fails the open (design D3). Verify: `nfr_rel_002_test_synchronous_sets_full_or_normal_only` checks the accepted values and reads `PRAGMA synchronous` = 1 after `NORMAL` (the test does not set the environment variable, because other tests open stores at the same time).

## 3. Load test and soak

- [x] 3.1 `nfr_rel_002_actor_load_at_900_shots`: at 100, 300, 600 and the last shot count, print one line `phases <count> shots:` with the p50 and the largest value of each phase for full and light writes, and one line `wal <count> shots:` with the checkpoint values, `size_bytes` and `wal_bytes` (design D4). No limit changes. Verify: `OOSST_LOAD_SHOTS=100 cargo test --release -p oosst-station --bin oosst-station nfr_rel_002_actor_load_at_900_shots -- --ignored --nocapture` prints the lines.
- [x] 3.2 `latency_line` of `tests/soak.rs`: add the largest value of each phase in the last 5 s and since start, the checkpoint values, `size_bytes` and `wal_bytes`. No soak check or limit changes. Verify: `OOSST_SOAK_SECONDS=120 cargo test --release -p oosst-station --test soak -- --ignored --nocapture` prints them.
- [x] 3.3 `nightly.yml`, job `soak-windows`: run the actor load test before the soak; the soak step runs with `if: ${{ !cancelled() }}` (design D5). Verify: `cargo test -p xtask` and a YAML parse; the next Nightly run shows the lines.

## 4. Measurements

- [x] 4.1 Windows 11 VM (design D6): one release build of this branch; the actor load test as installed, with a scanner exclusion of the test folder, and with `OOSST_TEST_HISTORY_SYNCHRONOUS=NORMAL`; then a 30 min soak at 100 fps as installed. Remove the exclusion after the run. Record the `phases` and `wal` lines of each run in `openspec/GAPS.md` ("Soak", Windows). Verify: the GAPS entry has the values of the four runs.
- [x] 4.2 The same actor load test on the Linux development host, for the comparison. Verify: the GAPS entry has the Linux values.
- [x] 4.3 Write the result for the owner in the GAPS entry: the slow phase, and which fix (a1, a2, a3 or a change of `synchronous` or of the checkpoint) the values support. Verify: review.

## 5. Documentation and verification

- [x] 5.1 docs/17 §4.1 (`write_phases_us`, `checkpoints`), docs/19 §2.7 (the soak line), `CHANGELOG.md`. Verify: review.
- [x] 5.2 `openspec validate --all --strict`, `npm --prefix web run build`, `cargo xtask ci`, and Windows clippy (`cargo clippy --target x86_64-pc-windows-gnu --workspace --all-targets -- -D warnings`). Verify: all pass.
- [x] 5.3 Read the next Windows Nightly run after the merge and add its `phases` and `wal` lines to the GAPS entry. Verify: the GAPS entry has the run id and the values. Result (2026-12-21): runs 50844393120, 50844412283 and 50844430683, see `openspec/GAPS.md`, "Soak".

## Workflow follow-up

- Archive this change with `/opsx:archive` after 5.3, and delete the archive folder in the same pull request.
