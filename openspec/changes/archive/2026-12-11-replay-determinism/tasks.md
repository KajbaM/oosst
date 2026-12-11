# Tasks

## 1. Reproduce and test first

- [x] 1.1 Add the counts of design D5 to the replay output (one console line) without the exit status yet. Run `fr_data_009_replay_emits_the_shots_and_repeats_within_tolerance` 10 times under CPU load (for example `stress-ng --cpu <cores>` or a parallel `cargo build` of another worktree). Verify: write the counts of each failed run into the task notes; a failed run has dropped frames or timeout decisions.
- [x] 1.2 Add the test hook `OOSST_REPLAY_VISION_DELAY_US` (design D6). Write the test `fr_data_009_replay_with_a_slow_pipeline_gives_the_same_decisions` in `crates/oosst-station/tests/replay.rs`: one replay without and one with a delay of 30 ms per frame; same shots and sound decisions within docs/19 §3.3; 0 dropped frames and 0 dropped audio samples. Verify: the test fails before 2.x.

## 2. Lossless replay

- [x] 2.1 Lossless dataset camera (design D1): the dataset `FrameSource` reports that it is lossless, and the capture loop waits for space in the hand-off queue for such a source. Unit test: a lossless source and a slow consumer lose no frame; a normal source still drops the oldest and counts it (FR-DATA-009 "Live capture keeps drop-oldest"). Verify: `cargo test -p oosst-station`.
- [x] 2.2 Dataset microphone waits for ring space (design D2). Unit test: the dataset microphone with a slow DSP consumer loses no sample; the real audio callback path still uses `force_push`. Verify: `cargo test -p oosst-station`.
- [x] 2.3 Decision timeout on the data clock in a replay (design D3). Unit test of the decider: in replay mode, a wall clock after the timeout and a newest frame before it give no decision; after the last frame of the dataset, the wall clock applies. Verify: `cargo test -p oosst-station`.
- [x] 2.4 End of the replay follows the data, with the safety limit (design D4). Verify: the test of 1.2 replays the whole dataset with the 30 ms delay, and the second replay has the shots after 10 s.
- [x] 2.5 Exit status (design D5): `replay` exits with an error when frames, audio samples or forwarded samples were lost. Unit test of the exit decision: counts with a dropped frame, a dropped audio sample or a cursor jump give an error that names the counts; timeout decisions alone give no error. Verify: `cargo test -p oosst-station`.

## 3. Verification and documentation

- [x] 3.1 Run the test of 1.2 and `fr_data_009_replay_emits_the_shots_and_repeats_within_tolerance` 10 times each under the CPU load of 1.1. Verify: the two replays of each recorded dataset give the same shots, sound decisions and counts, with 0 lost data; write any actor wall-clock difference (design, Risks) into the task notes.
  - Criterion changed on 2026-12-11 by the project owner. It was "20 of 20 pass". The record step of the tests uses the simulated camera in real time and loses frames under load; the new change `lossless-record-simulator` fixes it. Result: 40 of 40 replay pairs agreed on 2026-12-10 and 20 of 20 on 2026-12-03 (task notes).
- [x] 3.2 Run `cargo xtask golden`. Verify: `synthetic_ap10_steady` passes without a change of `expected.json`.
- [x] 3.3 Update docs/14 rule A4 and docs/19 §3.2 (design D7), and the FR-DATA-009 entries in `openspec/GAPS.md` ("Flaky tests"). Verify: `cargo xtask links` and `openspec validate --all --strict` pass.
- [x] 3.4 Run `cargo xtask ci`, `cargo xtask web`, and the full e2e suite. Verify: all pass, except the flakes that `openspec/GAPS.md` lists.

## 4. Render-ahead simulated camera (design D8, added 2026-12-03 by the project owner)

- [x] 4.1 Write the tests first for `sim/render_ahead.rs`: the frames come in index order with the same bytes as a direct render; more than one worker renders at the same time; a new trajectory version or a new step clears the buffer, and the next frames use the new version. Then implement `RenderAhead`. Verify: `cargo test -p oosst-station render_ahead`.
- [x] 4.2 Use `RenderAhead` in the scenario sensor of `sim/camera.rs`, and add the late frames of the simulated camera to the soak summary line. Verify: `cargo test -p oosst-station --test simulator_pipeline --test record_raw` passes, and a 120 s release soak at 250 fps on the development host has 0 late frames or names the count in these notes.
- [x] 4.3 Update docs/19 §4.5 and the module comment of `sim/camera.rs`. Verify: `cargo xtask links` and `openspec validate --all --strict` pass.

- [x] 4.4 Found during 4.2: each `record-raw` drain took items until the tap was empty. With the render-ahead camera on 2 busy CPUs, frames came as fast as the writer compressed them, so the drain never returned: the recording ran past its 15 s for 10 minutes and wrote 9 GB. Each drain now takes only the items that are in the tap when it starts. Test first: `fr_data_009_writer_stops_at_the_duration_while_frames_keep_coming` (the writer ran 6.1 s for a 0.2 s duration before the fix). Verify: `cargo test -p oosst-station --bin oosst-station recording::`.

## Task notes

<!-- Counts of 1.1, actor differences of 3.1. -->

### 1.1 Counts under load (2026-12-03)

Load: 44 busy-loop shells on 22 cores (no `stress-ng` on the host). Debug build. Each run records a 15 s dataset and replays it 2 times. A run under this load takes about 4 minutes, so the test stopped after 4 runs (8 replays) instead of 10. The result was the same in each run.

| Run | Replay | Dropped frames | Dropped audio samples | Dropped audio periods | Cursor jumps | Timeout decisions | Result |
|---|---|---|---|---|---|---|---|
| 1 | 1 | 62 | 353 915 | 0 | 0 | 0 | fail |
| 1 | 2 | 0 | 0 | 0 | 0 | 0 | |
| 2 | 1 | 353 | 449 152 | 0 | 0 | 1 | fail |
| 2 | 2 | 238 | 0 | 0 | 0 | 1 | |
| 3 | 1 | 128 | 0 | 0 | 0 | 1 | fail |
| 3 | 2 | 9 | 0 | 0 | 0 | 1 | |
| 4 | 1 | 15 | 0 | 0 | 0 | 0 | fail |
| 4 | 2 | 174 | 0 | 0 | 0 | 0 | |

Each failed run has dropped frames, and 3 of 4 have timeout decisions or dropped audio samples. The audio sample ring (5 s) also overflowed, so design D2 is necessary.

### 1.2 and 2.x (2026-12-03)

- 1.2: the slow-pipeline test failed before 2.4 (the replay ended at the wall-clock end: 0 shots, 1 sound decision) and with the drop-oldest hand-off put back (974 dropped frames; `replay` exited with the counts). It passes with 2.1 to 2.5.
- 2.3: the unit tests are at the clock level (`sim/dataset.rs`, `fr_data_009_replay_clock_follows_the_newest_frame_until_the_last_frame` and `fr_data_009_replay_decision_timeout_runs_on_the_data_clock`, with core `DecisionTiming`). The decider, the actor and the input loop call the same rule through `SimDevices::replay_clock`.
- 2.4: a kept run of a 15 s dataset with `OOSST_REPLAY_VISION_DELAY_US=30000` took 48 s. It gave the shots at 5.178 s and 11.169 s, the same as `truth.json`, with 0 dropped data.
- 2.5: `fr_data_009_replay_that_drops_data_fails_and_names_the_counts` (`recording.rs`).

Found while reading the code for 2.x (design, Risks):

- The dataset camera gave a late frame the arrival time `now`. `frame_time` uses the arrival time when the driver stamp is more than 1 s older than the arrival, so a lag of more than 1 s would change the frame times. The dataset camera now gives the dataset time as the arrival time.
- The session actor runs the episode stall check (`trace_gap_us`), the post-shot end and the trace gate on its session clock, which follows the wall clock. A lag longer than the trace gap would end an episode, and the re-arm rule could then reject a shot. In a replay, the actor clock now follows the newest camera sample that reached the actor, with the same rule as the decider (design D3).

### 3.1 Load runs (2026-12-03): see also the runs of 2026-12-10 below and the owner decision in task 3.1

The criterion "20 of 20 pass under the CPU load of 1.1" is not met. Each failure comes from the record step of the tests, not from the replay:

- Under the 1.1 load (44 busy loops on 22 cores), `record-raw --simulate` recorded 63 to 289 of about 1500 frames, or got `complete: false`. 8 of 8 runs of `fr_data_009_replay_emits_the_shots_and_repeats_within_tolerance` failed: the comparison with `truth.json` (positions 0.1 to 0.6 mm off) or "no shot in 15 s". Under 22 busy loops: 5 of 5 failed the same way (360 to 942 frames). The slow-pipeline test passed 4 of 5; the failure had a recording with no shot.
- The replays were the same in every run: 0 dropped frames, 0 dropped audio samples, 0 cursor jumps and 0 timeout decisions in all 40 replays after the fix.
- Direct measurement of the replay: 5 kept datasets (63 to 1454 frames), 1 replay without load and 4 replays under the 1.1 load each. 20 of 20 loaded replays gave the same shots (time within 500 µs, position within 0.05 mm) and the same sound decisions as the replay without load.
- Before the forwarded-sample rule (design D3), 2 of 8 runs had two replays that did not agree (`not_aiming` in one of them) with 0 dropped data. After it, no disagreement in 40 replays.
- Actor wall-clock differences (design, Risks): the held `sound` messages without an envelope are released after `SOUND_HOLD` on the wall clock (`release_held_sounds`). That changes only the time of a message, not a decision.

The record step uses the simulated camera in real time, as `fr_cap_011` does (proposal, "Out of scope"; `openspec/GAPS.md`). The test messages now name the frame count of the recording. Proposal for the owner: change the criterion of 3.1 to "the replays of recorded datasets under the 1.1 load give the same decisions" (done above), and track the record step with `fr_cap_011`.

### 3.1 Load runs again with the render-ahead camera (2026-12-10)

Commit `034b856` (`main`, with the render-ahead camera of group 4), debug build, the load of 1.1 (44 busy loops on 22 cores), each test 10 times, one run after the other (09:22 to 10:01).

| Test | Passed | Recording (frames of about 1500, `complete`) | Both replays the same | Failures |
|---|---|---|---|---|
| `fr_data_009_replay_with_a_slow_pipeline_gives_the_same_decisions` | 9 of 10 | 676 to 1536; `complete: false` in 6 | 10 of 10 | 1: no shot in the recording (676 frames) |
| `fr_data_009_replay_emits_the_shots_and_repeats_within_tolerance` | 2 of 10 | 889 to 1518; `complete: false` in 3 | 10 of 10 | 1: no shot; 3: shot count different from `truth.json`; 4: positions different from `truth.json` |

- The replays: in all 20 runs the two replays of a dataset gave the same shots, sound decisions and counts. Dropped frames, dropped audio samples, dropped audio periods and cursor jumps were 0 in all 40 replays. 5 datasets had 1 or 2 timeout decisions, the same number in both replays of the dataset: a timeout on the data clock is a part of the dataset, not of the run.
- The recording: each failure comes from the record step (`record-raw --simulate`). The render-ahead camera does not keep the recording complete when the host has twice as many busy threads as cores. The simulated camera still runs in real time.
- So the criterion "20 of 20 pass under the CPU load of 1.1" is still not met, and the cause is the same as on 2026-12-03. The proposal above stays: change the criterion to "the replays of recorded datasets under the 1.1 load give the same decisions" (met: 40 of 40 replay pairs on 2026-12-10, 20 of 20 on 2026-12-03). For the record step, option 1 (a lossless simulator for `record-raw --simulate`) is the recommended fix, because the same weakness makes `fr_cap_011` and `fr_cal_010` flaky (openspec/GAPS.md, "Flaky tests").

### CI run of pull request 26 (2026-12-03, run 47142500551)

`fr_data_009_replay_emits_the_shots_and_repeats_within_tolerance` failed on Ubuntu again, now with the record step only:

- The record step recorded 1342 frames, `complete: true`, at 89 fps instead of 100 fps (`driver_gaps` 161).
- The two replays gave the same result, with 0 lost data: 0 shots, and both sound events `not_aiming`. The slow-pipeline test passed.
- Reproduced on this host: `record-raw --simulate` on 2 CPUs (`taskset -c 0,1`) with a busy loop on each. One of three recordings gave the same result (1230 frames, `complete: true`, both shots `not_aiming`). The other two had `complete: false`, and the simulator gave three sound events at other times.
- The cause is in the recording. The stored sound events give "Need 300 ms of continuous tracking before trigger" (G4). The simulated camera skips frames when it is more than 3 frames late (`sim/camera.rs`, `LATE_FRAMES`). The recording then has gaps of 50 ms within 300 ms before each shot. `trace.gap_break_ms` "auto" is 40 ms at 100 fps, so G4 rejects the shot. This is correct for that dataset.
- Frame loss alone does not change the decisions: the same 1454-frame dataset without every 9th, 5th or 3rd frame (no gap of more than 40 ms) gave both shots.

So the replay is deterministic, but the test is not: its record step depends on the CPU. Options for the owner (none is done):

1. A lossless simulator for `record-raw --simulate`: the simulated camera renders each frame of the scenario, also when it is late, and the record taps wait (as the replay does, design D1). The real-time simulator of a live session keeps the skip rule.
2. The simulated camera renders ahead of time into a queue, so its own CPU time does not make gaps. This also helps `fr_cap_011` and the soak drops, because a real camera does not use the host CPU to make a frame. Measured on 2026-12-03 (`openspec/GAPS.md`, "Soak"): one thread needs about 6.7 ms for each frame, so the render-ahead queue needs more than one render thread to reach 250 fps.
3. The test replays a committed dataset instead of a new recording. This changes the FR-DATA-009 test, so it needs a spec change.

### 3.4 Gates (2026-12-03)

`cargo xtask ci` passed (9 min 21 s). `cargo xtask web` passed after a Prettier fix of `wizard.spec.ts`. Two full e2e runs: 143 and 142 passed; FR-PRO-001 failed in both and FR-UI-003 in the second (both pass alone), so the 33 dependent tests did not run. Project by project with `--no-deps`, the 33 passed except NFR-LAT-002, which is near its limit on this host also without this change. Details: `openspec/GAPS.md`, "Flaky tests".

## Workflow follow-up

- After the merge, `ci-release-process` task 2.1 needs a pull request run with a green CI.
- `fr_cap_011` (simulator in real time, Windows) is not in this change (proposal, "Out of scope").
- Archive with `/opsx:archive`.

### 4.2 Record step under load (2026-12-03)

The reproduction of "CI run of pull request 26" (`record-raw --simulate accuracy_ap10.json --duration 15` on 2 CPUs with a busy loop on each, then a replay without load), with the render-ahead camera and the drain fix:

| Run | Frames | `complete` | Replay |
|---|---|---|---|
| 1 | 1509 | true | 2 shots (both); a third sound event `not_aiming` |
| 2 | 1395 | true | 1 shot; the second shot `not_aiming` |
| 3 | 1453 | true | 2 shots (both) |

Before the change, the same load gave `complete: false` in 2 of 3 runs and both shots `not_aiming` in the third. On 2 busy CPUs the camera still skips some frames, because the workers and the pipeline share the two CPUs with the busy loops. A CI runner has 4 CPUs and no busy loops.


### 4.2 Soak at 250 fps (2026-12-03, 23:00)

`cargo test -p oosst-station --test simulator_pipeline --test record_raw` passes (part of `cargo xtask ci`, all gates passed). The 120 s release soak (`OOSST_SOAK_SECONDS=120`, no other load) gave `rss 51060 → 64532 kB, p95 8.37 → 0.00 ms (max 19.68), drops 355, camera late 252 of 36732`. The camera was late for 0.7 % of the frames. Before the render-ahead camera it skipped 42 %. The host was in the `low-power` platform profile during this run (CPU limit 1.4 GHz, `intel_pstate/max_perf_pct` 50), so the pipeline drops are not valid for NFR-PERF-001. The soak fails on these drops; see `openspec/GAPS.md`, "Soak".
