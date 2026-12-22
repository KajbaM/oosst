# Tasks

## 1. Test first

- [x] 1.1 Write `fr_data_009_simulated_recording_with_a_slow_pipeline_loses_no_data` in `crates/oosst-station/tests/record_raw.rs`: `record-raw --simulate accuracy_ap10.json --duration 15` with `OOSST_REPLAY_VISION_DELAY_US=30000`; then a replay of the dataset. Check the scenario "Simulated recording with a slow pipeline" of the delta spec. Verify: the test fails before group 2 and names the frame count and `complete`.

## 2. Lossless simulated recording

- [x] 2.1 Record mode in `SimDevices` (design D1), set only by `record-raw --simulate`. Unit test: a live session and `replay` do not have it. Verify: `cargo test -p oosst-station sim::`.
- [x] 2.2 The sensor delivers each frame in record mode, with the scenario time as the arrival time (design D2). Unit test: a sensor that is 10 frames late delivers each index in order with 0 `frames_late`; without record mode it still skips and counts. Verify: `cargo test -p oosst-station sim::camera`.
- [x] 2.3 Lossless hand-off and taps (design D3): `SimCamera::lossless()` in record mode, the lossless flag of `RecorderTap` with the wait count, and the microphone that waits for ring space. Unit tests: a lossless tap with a slow writer loses no frame and no sample and counts the waits; a normal tap still drops the oldest and counts it; a stop ends a wait. Verify: `cargo test -p oosst-station recording::`.
- [x] 2.4 End on the data with the safety limit (design D4). Unit test of the end decision: the newest frame time and the audio count before and after the end of the duration; the safety limit gives `complete: false` with the reason. Verify: `cargo test -p oosst-station recording::`.
- [x] 2.5 The vision delay hook for each lossless source (design D5). Verify: the test of 1.1 passes.
- [x] 2.6 The microphone is paced by the camera clock in record mode (design D7), and the writer does not cut the audio. Unit tests: in record mode the microphone delivers no audio after the camera clock plus one period; in a live session and in `replay` it does not wait for the camera. Verify: `cargo test -p oosst-station sim::microphone`, and the test of 1.1 passes with the audio length equal to the frame span within 0.1 s.
- [x] 2.7 One time window for the frames and the audio (design D8). Unit test: `fr_data_009_lossless_tap_takes_one_time_window`. Verify: `cargo test -p oosst-station recording::`, and the tests of `record_raw.rs` pass.

## 3. Verification and documentation

- [x] 3.1 Run `fr_data_009_replay_emits_the_shots_and_repeats_within_tolerance`, `fr_data_009_replay_with_a_slow_pipeline_gives_the_same_decisions` and the test of 1.1 10 times each under the load of `replay-determinism` task 1.1 (44 busy loops on 22 cores). Verify: 30 of 30 pass; write the frame counts into the task notes.
- [x] 3.2 Run `cargo xtask golden`. Verify: `synthetic_ap10_steady` passes without a change of `expected.json`.
- [x] 3.3 Update docs/14 principle 3 and docs/19 §3.2 (design D6), and the record step entry of `openspec/GAPS.md` ("Flaky tests"). Verify: `cargo xtask links` and `openspec validate --all --strict` pass.
- [ ] 3.4 Run `cargo xtask ci`, `cargo xtask web`, the full e2e suite and the Windows clippy. Verify: all pass, except the flakes that `openspec/GAPS.md` lists.

## Task notes

<!-- Frame counts of 3.1. -->

Task 1.1 (2026-12-11): before group 2 the test failed with "the recording has 1502 frames in 15.0 s, complete true": `record-raw` did not read the vision delay, and its console line had no late frame count.

Task 2.5 (2026-12-11): the first run with groups 1 and 2 failed. The recording had 1533 frames and 47.9 s of audio, because the simulated microphone runs in real time and the camera waited for the slow vision thread. The replay heard the next scenario shot after the last frame and gave a `not_aiming` sound event that `truth.json` does not have. A first fix cut the audio at the last frame in the writer; the owner rejected it, and task 2.6 (design D7) replaces it.

Task 2.6 (2026-12-11): with the microphone paced by the camera clock and no audio cut, the record_raw tests passed 3 of 3. Each slow recording had 1504 frames (15.03 s span) and 724 224 audio samples (15.088 s), so the audio span is 0.058 s longer than the frame span. The tap and the writer moved to `recording/writer.rs` to keep `recording.rs` near the file size rule.

Task 3.1 (2026-12-12): failed, 27 of 30 passed. The run used 44 `yes` loops on 22 cores (load average 32 to 43), on `main` at 23643a0.
- `fr_data_009_replay_with_a_slow_pipeline_gives_the_same_decisions`: 10 of 10 passed.
- `fr_data_009_simulated_recording_with_a_slow_pipeline_loses_no_data`: 9 of 10 passed. Run 4 failed: "15.472 s of audio for 15.07 s of frames; the recording has 1508 frames in 15.0 s, complete true". `record-raw` reported 1508 frames, 742 656 audio samples, late frames 0, tap waits 0.
- `fr_data_009_replay_emits_the_shots_and_repeats_within_tolerance`: 8 of 10 passed. Runs 6 and 7 failed with a third sound decision `(false, "not_aiming")`; the recordings had 1649 and 1538 frames in 15.0 s, complete true. The replay counts were 0 dropped frames, 0 dropped audio samples, 0 cursor jumps and 1 timeout decision.

Cause of the record_raw failure: `SimDevices::audio_may_start` lets the microphone run while no camera clock exists. Under load the camera delivers its first frame about 0.4 s after the microphone starts, so the dataset starts with audio that has no frames. Design D7 covers the end of the recording, not its start. The replay failures can have the same cause, but this is not proven.

Options for the owner (not built):
1. In record mode, the microphone also waits until the camera clock exists, with a time limit and a counted, logged timeout (no deadlock when no camera opens).
2. `record-raw` arms the writer at the first frame and the first audio period after it, so the dataset starts with both.

Task 3.1, owner option 1 (2026-12-12, branch `lossless-mic-wait`, commit `cb112a3`, not merged). The owner chose option 1. Two fixes were built and run under the same load (44 `yes` loops on 22 cores):
- D8: in record mode the simulated microphone waits for the first camera frame (10 s limit, counted timeout) and starts its audio at the frame time. Result: 21 of 30 (replay 2 of 10, slow replay 10 of 10, record 8 of 10).
- D9: the end decision of the writer uses the session time of the newest mapped audio sample, not of the first sample. The map of the first sample comes from the audio clock model while it still converges. Result with D8 and D9: 26 of 30 (replay 7 of 10, slow replay 10 of 10, record 9 of 10).
- Finding: the failed replays come from recordings that run past their duration. Examples: 1795 frames (17.95 s) and 21.9 s of audio for a 15 s recording with D8; 1746 frames and 20.3 s of audio with D8 and D9. The replay then hears the third scenario shot at about 17.65 s. `truth.json` leaves that shot out, because it is less than 0.5 s before the last frame, but the replay decides it (`not_aiming` or a shot). So the end on the data (D4) does not stop the recording at the end of the duration under load. The exact cause is not found.
- The record test failed once in each run with 15.25 s to 15.38 s of audio for 15.06 s to 15.23 s of frames (limit 0.1 s).
- Neither fix is in release 0.8.5: the results are not better than the baseline (27 of 30). Next step: log the end decision values (newest frame time, audio end, `end_us`) of each 20 ms loop in a failed recording.

Task 3.1 with design D8 (2026-12-23): passed, 30 of 30 (10 of 10 for each test). The run used 44 busy loops on 22 processors, with 6 tests at the same time, so the load was higher than in the earlier runs. Each of the 30 recordings has 1501 frames, 720 000 audio samples, 0 late frames and `complete` true. The branch also has the change `replay-first-shot` (the dataset camera waits for a late audio thread), which removes the other cause of a wrong replay under load.
