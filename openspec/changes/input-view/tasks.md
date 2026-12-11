# Tasks

One pull request, stacked on `shot-work-flat` group 1 (the latency stages, task 1.2).

## 1. Input view

- [x] 1.1 Write the test `nfr_rel_002_input_view_has_the_snapshot_fields` (the input view equals the fields of `rest_snapshot`, also right after a change). Then add `InputView`, `Command::InputView` and `Actor::input_view`, and use them in `run_inputs`, `audio_step` and the shot decider. Verify: `cargo test -p oosst-station` and `cargo clippy -p oosst-station --all-targets -- -D warnings` pass.
- [x] 1.2 Print the times of `input_view` and `rest_snapshot` in the actor load test. Verify: at 900 shots `input_view` is at most 0.01 ms (p50); write the values into the task notes.

## 2. Verification

- [x] 2.1 Run a 1 h soak with the fix (release, idle development host, `systemd-inhibit`). Verify: the p95 drift check passes, or the task notes name the stage or the sample kind that still grows.
- [x] 2.2 Run the 2 h soak with glibc. Verify: write the result into `openspec/GAPS.md` ("Soak").
- [x] 2.3 Run `cargo xtask ci`, `npm --prefix web test`, the e2e tests of the shot decider and the live session, and the Windows clippy. Verify: all pass, except the flakes that `openspec/GAPS.md` lists.

## Task notes

### 1.2 Actor load test (2026-12-10, release, idle development host)

| Shots | `input_view` p50 (ms) | `rest_snapshot` p50 (ms) |
|---|---|---|
| 100 | 0.0001 | 0.201 |
| 300 | 0.0001 | 0.637 |
| 600 | 0.0001 | 1.168 |
| 900 | 0.0001 | 1.948 |

### 2.1 Soak of 1 h with the fix (2026-12-10)

Release build, glibc, idle development host, `systemd-inhibit`, `OOSST_SOAK_SECONDS=3600`, 4 to 248 shots. The code of this change with the experiment of the proposal (round trip and latency by sample kind, not merged). The test passed.

| | Before the fix (start → end) | With the fix (start → end) |
|---|---|---|
| Aim latency p95 | 6.56 → 7.71 ms (1.18 ×), max 9.08 ms | 6.63 → 6.78 ms (1.02 ×), max 7.19 ms |
| Round trip of the input loop request, p50 | 0.033 → 1.389 ms | 0.006 → 0.007 ms |
| Round trip of the input loop request, p95 | 0.066 → 2.137 ms | 0.015 → 0.014 ms |
| Classified samples, p95 | 7.26 → 11.06 ms | 7.05 → 7.32 ms |
| Provisional samples, p95 | 5.47 → 6.23 ms | 5.48 → 5.43 ms |
| Memory after the warm-up | 92676 → 126024 kB | 92588 → 120412 kB |

- The median of the p95 values of the diagnostics samples each minute: 6.49 ms in the first third, 6.57 ms in the middle third and 6.68 ms in the last third (before the fix: 6.59, 7.15 and 7.74 ms). A small trend stays. It correlates with the shot count (0.34). The shot and write steps of the actor (`shot-work-flat`) are the probable cause.

## Workflow follow-up

- `shot-work-flat`: update its proposal and design (`/opsx:update`). The drift comes from the snapshot request of the input loop. The actor steps of D2 to D8 make the shot and write steps flat, but they are not the cause of the drift.

### 2.2 Soak of 2 h (2026-12-11)

Release build, glibc, idle development host, `systemd-inhibit`, `OOSST_SOAK_SECONDS=7200`, the code of the top of the stack (`live-metrics-stored`), 4 to 485 shots. Result in `openspec/GAPS.md` ("Soak"): p95 6.44 → 6.96 ms (1.08 ×), largest p95 8.48 ms, 0 drops. The p95 drift check passes. The memory check fails: the growth after the warm-up is 51856 kB, the limit is 51200 kB. The growth comes from the allocator (GAPS), not from this change.

An earlier 2 h run on 2026-12-11 is not valid: `cargo xtask ci` ran on the same host for 18 min of it.

### 2.3 Gates (2026-12-11, on the top of the stack)

`cargo xtask ci`, `cargo xtask web` (316 vitest tests), the full e2e suite (177 passed, 1 skipped) and the Windows clippy pass.
