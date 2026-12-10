# Tasks

Each group is one pull request of a stack (about 800 changed lines or fewer). Run the measurements in release mode on the idle development host, with `systemd-inhibit`, one run at a time, with the own target directory of the worktree.

## 1. Measurement (design D1)

- [ ] 1.1 Extend `nfr_rel_002_actor_load_at_900_shots` (`session_actor/tests_flush.rs`) with the work for each camera sample (p50, p99), the parts of `sync_snapshot` (`session::summary`, `available_actions`, the episode sync), the parts of a shot (scoring and engine, `patch_mpi_metrics`) and the parts of a full write (`sync_snapshot`, snapshot copy, engine copy, wait for the writer; in the writer `snapshot_json` and the row compare). Verify: the test prints all parts at 100, 300, 600 and 900 shots; write the table into the task notes.
- [ ] 1.2 Write the test `nfr_lat_001_aim_latency_stages_add_up_to_the_aim_latency` first: for simulated camera samples with known instants, the three stage values (frame to vision end, vision end to actor, actor to emission) add up to the aim latency of each sample. Then record the two instants for each camera sample, keep the stage p95 values in the actor, and show them as `session.aim_latency_stages_ms` in `GET /api/v1/diagnostics`. Update docs/17 (diagnostics). Verify: the test passes; `cargo test -p oosst-station diagnostics` passes.
- [ ] 1.3 Print the stage p95 values at the start and the end of the soak (`tests/soak.rs`), and run a 1 h soak. Verify: the task notes name the stage that grows and the size of each D2 to D8 part at 900 shots. Mark in the notes which of D2 to D8 are necessary (10 % or more of a step at 900 shots, or of the drift).

## 2. Guard tests for unchanged results

- [ ] 2.1 Write the test `nfr_rel_002_fr_met_002_live_metrics_equal_a_recompute`: an actor camera session of 200 shots with a correction, a promotion and a delete; at the end, the metric values of each shot in the snapshot equal a recompute of the stored session (FR-DATA-007), and the stored shot and episode rows equal the rows of a full rewrite. Verify: it passes on `main` before any fix.

## 3. Fixes (only the parts that 1.3 marks as necessary)

Tick a task that 1.3 does not mark as necessary, with the reason and the measured part in its note.

- [ ] 3.1 D3: write the property test `nfr_rel_002_allows_equals_apply_on_a_copy` in the core first (random session states, all lifecycle commands: `allows` equals `apply_mut(..).is_ok()` on a clone). Then add `SessionState::allows` with the checks that `apply_mut` also uses, and use it in `available_actions`. Verify: the property test, `cargo test -p oosst-core session` and 2.1 pass.
- [ ] 3.2 D4: compute `session::summary` in `sync_snapshot` only after an engine change. If 1.1 shows the summary as large for each shot too, add the incremental series summary to the core, with a test that compares it with `session::summary` after each event of the recorded test sessions. Verify: 2.1 and the session tests pass.
- [ ] 3.3 D2 step 1: write the test `nfr_rel_002_fr_shot_006_patch_skips_shots_with_unchanged_centres` first (the patch of a session with a 10a0 centre for each series runs only the shots of the series of the new shot, and its values equal a full patch). Then keep the last centres of each shot and skip the unchanged ones. Verify: the test and 2.1 pass.
- [ ] 3.4 D2 step 2, only if 3.3 is not enough: write the test `nfr_rel_002_fr_shot_006_patch_result_with_an_old_revision_is_not_applied` first. Then compute the patch in the blocking pool and apply its result in the actor by `shots_revision`. Verify: the test, 2.1, and the e2e tests of the metrics patch (`web/e2e/`) pass.
- [ ] 3.5 D7: write the test `nfr_rel_002_fr_shot_006_compact_kept_samples_give_the_same_patch` first (a session of 50 shots gives bit-equal patch values with the compact and the full samples; a test for the window edge). Check if the 0.5 s margin is necessary. Then add the compact sample type (core, A2) and use it in `shot_points`. Verify: the test, `nfr_rel_002_fr_shot_006_kept_shot_points_cover_the_control_window_only` with its capacity check, and 2.1 pass; the task note has the bytes of `shot_points` for each shot before and after.
- [ ] 3.6 D5: write the test `fr_data_002_full_write_stores_only_changed_rows_with_the_same_result` first. Then send the changed shot and episode ids with each full write, and compare only these rows in the writer. Verify: the test, 2.1, `crash_recovery.rs` and the history tests pass.
- [ ] 3.7 D6: if 1.1 shows the snapshot copy as large, make `Snapshot.shots` a `Vec<Arc<ShotView>>`. Write the test first: the JSON of the snapshot and of each `state` message does not change. Verify: the test, the protocol tests and 2.1 pass.
- [ ] 3.8 D8, only if the wait for the writer is still large after 3.6 and 3.7: write ADR-023 in docs/15 first. Write the tests first: a write with a new shot is still committed before `shot.created`; a failed write without a new shot stops the session at the next write and rolls back to the last stored state; the crash test loses at most 1 s of trace. Then implement. Verify: the tests, `crash_recovery.rs` and the NFR-REL-001 tests pass.

## 4. Verification

- [ ] 4.1 Run the actor load test (1.1) after the fixes. Verify: at 900 shots each step is at most 2 × its p50 at 100 shots (the NFR-REL-002 scenario); write the before and after table into the task notes and into `openspec/GAPS.md` ("Soak").
- [ ] 4.2 Run the 2 h soak with glibc on the idle development host. Verify: the p95 drift check passes (p95 at the end ≤ 1.1 × p95 at the start); write the result and the stage p95 values into `openspec/GAPS.md` ("Soak"). If the memory check fails only by the allocator, write that too; the allocator is a separate decision.
- [ ] 4.3 Update docs/19 §2.7 (the actor load test and the latency stages). Verify: `cargo xtask links` and `openspec validate --all --strict` pass.
- [ ] 4.4 Run `cargo xtask ci`, `cargo xtask web`, the full e2e suite, and the Windows clippy. Verify: all pass, except the flakes that `openspec/GAPS.md` lists.

## Task notes

<!-- Tables of 1.1 and 1.3, the parts that are necessary, and the before and after values of 3.x and 4.x. -->

## Workflow follow-up

- `actor-flush-load`: its task group 4 (compact kept samples) is task 3.5 here. When the project owner agrees, tick group 4 there with a note to this change, and archive `actor-flush-load`.
- After this change: compare the allocators on speed (aim latency p50, p95 and p99, CPU for each thread, the actor steps of 1.1) and on memory, on Linux and Windows, for the allocator ADR.
