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

- [ ] 3.1 Run the test of 1.2 and `fr_data_009_replay_emits_the_shots_and_repeats_within_tolerance` 10 times each under the CPU load of 1.1. Verify: 20 of 20 pass; write any actor wall-clock difference (design, Risks) into the task notes.
- [ ] 3.2 Run `cargo xtask golden`. Verify: `synthetic_ap10_steady` passes without a change of `expected.json`.
- [ ] 3.3 Update docs/14 rule A4 and docs/19 §3.2 (design D7), and the FR-DATA-009 entries in `openspec/GAPS.md` ("Flaky tests"). Verify: `cargo xtask links` and `openspec validate --all --strict` pass.
- [ ] 3.4 Run `cargo xtask ci`, `cargo xtask web`, and the full e2e suite. Verify: all pass, except the flakes that `openspec/GAPS.md` lists.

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

## Workflow follow-up

- After the merge, `ci-release-process` task 2.1 needs a pull request run with a green CI.
- `fr_cap_011` (simulator in real time, Windows) is not in this change (proposal, "Out of scope").
- Archive with `/opsx:archive`.
