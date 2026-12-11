# Tasks

The change has three stacked pull requests, each at or below about 800 changed lines. Pull request A adds the measurement only. Pull request B adds the light write and the shared snapshot. Pull request C makes the kept samples smaller, only if the measurement shows that it is necessary (design D4).

## 1. Pull request A: the measurement (design D1)

- [x] 1.1 Write the ignored test `nfr_rel_002_actor_load_at_900_shots` in `session_actor`: a manual clock, a History writer on a temporary library, camera samples at 250 Hz, a shot every 8 s up to 900 shots. Print the median and p95 time of the full commits, the periodic writes, `publish_state` and the metrics patch over the last 100 of each, and the bytes of each part (design D1). Verify: `cargo test --release -p oosst-station nfr_rel_002_actor_load_at_900_shots -- --ignored --nocapture` prints all values.
- [x] 1.2 Run 1.1 on `main` on an idle host. Write the numbers in `openspec/GAPS.md` ("Soak"), with the allocator results of 2026-12-08. Verify: the GAPS entry names the commit and the host.

## 2. Pull request B: the light periodic write (design D2)

- [x] 2.1 List each change of the session snapshot that does not call `mark_changed` (episodes, sound events, clock, timer, rejections, others). Mark each one that a crash must not lose, and write the list in design D2. Verify: the list is in design.md, and each change that must be durable calls `mark_changed`.
- [x] 2.2 Write the tests first: `fr_data_002_periodic_write_without_a_change` (900 shots, 20 periodic writes without a change: new chunks, `duration_us` and `updated_utc` in each write, `snapshot_json` in 2 of them) and `fr_data_002_recovered_session_after_a_quiet_period` (the actor stops without a last write 9 s after the last shot, and the library opens again: all published shots, `duration_us` at most 1 s less than the last published sample, snapshot at most 10 s older). The second test runs at actor level, because there the quiet period is exact; `crash_recovery.rs` (SIGKILL of the station) must still pass. The first test fails before 2.3.
- [x] 2.3 Add the light write to the History writer (`SaveRequest.light`, `save_light`) and to the actor loop (`periodic_write`), with `FULL_WRITE_EVERY` = 10. Put the rows back into the pending lists on a failure. Verify: 2.2 passes; `cargo test -p oosst-station`.
- [x] 2.4 Update docs/16 §5 (crash safety: the two write kinds and the age bound) and add the docs/21 question of design "Open Questions". Verify: `cargo xtask links`.

## 3. Pull request B: one snapshot copy for each commit (design D3)

- [x] 3.1 Write a test that a failed full commit after light writes rolls back to the last full commit, and that the live session then equals the stored session. The test fails before 3.2 only if the rollback state is wrong.
- [x] 3.2 Make `SaveRequest.snapshot` and `Saved.snapshot` an `Arc<Snapshot>`. Clone the engine for a full commit only. Verify: 3.1 passes; `cargo xtask ci`; Windows clippy.
- [x] 3.3 Run 1.1 again and write the numbers next to those of 1.2. Verify: the periodic write time at 900 shots does not grow with the shot count (compare 300, 600 and 900 shots).

## 4. Pull request C: smaller kept samples (design D4, only if 1.2 shows `shot_points` as 25 % or more of the heap growth for each shot)

Not in this change (2026-12-08): the kept samples are most of the live heap growth, but the live heap grows by only about 2.5 MB in 1000 s, and the allocator keeps most of the resident memory growth (`openspec/GAPS.md`, "Soak"). A later change can do this group.

- [x] 4.1 Write the test `nfr_rel_002_fr_shot_006_compact_kept_samples_give_the_same_patch`: a session of 50 shots gives bit-equal patch values with the compact and the full samples. Check if the 0.5 s margin is necessary, and add a test for the window edge. If 1.2 shows less than 25 %, write that in design D4 and tick 4.1 to 4.3 without the change.
  - Done in `shot-work-flat` task 3.5 (2026-12-11, PR #91, merged): core `KeptSamples` and `KeptPoint`, the tests `nfr_rel_002_fr_shot_006_compact_kept_samples_give_the_same_patch` and `nfr_rel_002_kept_samples_include_both_window_edges`. The 0.5 s margin is necessary (without it 96 of 200 centre metric sets change).
- [x] 4.2 Add the compact sample type (core, one implementation, A2) and use it in `shot_points`. Verify: 4.1 passes; the existing test `nfr_rel_002_fr_shot_006_kept_shot_points_cover_the_control_window_only` passes with its capacity check.
  - Done in `shot-work-flat` task 3.5; `nfr_rel_002_fr_shot_006_kept_shot_points_cover_the_control_window_only` passes with its capacity check.
- [x] 4.3 Run 1.1 again and write the bytes of `shot_points` for each shot. Verify: the GAPS entry has the before and after values.
  - Done in `shot-work-flat` task 3.5: `shot_points` is 8390 bytes for each shot at 900 shots (7.6 MB), before 13984 bytes (12.6 MB). `openspec/GAPS.md` ("Soak") has the values.

## 5. Verification

- [x] 5.1 Run the 2 h soak (`OOSST_SOAK_SECONDS=7200`) on an idle host with the default allocator, and with the allocator that the comparison of 2026-12-08 selects. Write both results in `openspec/GAPS.md` ("Soak"). If the memory or the p95 drift check still fails, write the next step there (proposal, "Out of scope"). Verify: the GAPS entry has both runs.
  - Result (2026-12-10): the comparison of 2026-12-08 selected no allocator (only mimalloc ran), so 5.1 ran three 2 h soaks: glibc, jemalloc and glibc with `MALLOC_ARENA_MAX=2` (`openspec/GAPS.md`, "Soak", "Allocator soaks after the stack"). glibc fails the memory check (62.2 MiB). jemalloc (49.1 MiB) and two glibc arenas (40.4 MiB) pass it. All three fail the p95 drift check (1.24 × to 1.61 ×). The next steps are in that GAPS entry.
- [x] 5.2 Run `cargo xtask ci`, `npm --prefix web test` and `npm --prefix web run e2e` on the stack top. Verify: all pass.
  - Result (2026-12-09, `main` at `ac70f89` with the merged changes, idle 22-core Linux host): `cargo xtask ci` passed, `cargo xtask web` passed (81 files, 314 tests), the e2e suite gave 177 passed and 1 skipped (E2E-02 included), and the clippy for `x86_64-pc-windows-gnu` passed.

## Workflow follow-up

- The project owner approves this change before the implementation starts.
- The allocator ADR (docs/15) is a separate change. It uses the results of 5.1.
- Archive this change after the merge of the last pull request.
