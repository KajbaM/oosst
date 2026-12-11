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

## 3. Verification and documentation

- [ ] 3.1 Run `fr_data_009_replay_emits_the_shots_and_repeats_within_tolerance`, `fr_data_009_replay_with_a_slow_pipeline_gives_the_same_decisions` and the test of 1.1 10 times each under the load of `replay-determinism` task 1.1 (44 busy loops on 22 cores). Verify: 30 of 30 pass; write the frame counts into the task notes.
- [x] 3.2 Run `cargo xtask golden`. Verify: `synthetic_ap10_steady` passes without a change of `expected.json`.
- [x] 3.3 Update docs/14 principle 3 and docs/19 §3.2 (design D6), and the record step entry of `openspec/GAPS.md` ("Flaky tests"). Verify: `cargo xtask links` and `openspec validate --all --strict` pass.
- [ ] 3.4 Run `cargo xtask ci`, `cargo xtask web`, the full e2e suite and the Windows clippy. Verify: all pass, except the flakes that `openspec/GAPS.md` lists.

## Task notes

<!-- Frame counts of 3.1. -->

Task 1.1 (2026-12-11): before group 2 the test failed with "the recording has 1502 frames in 15.0 s, complete true": `record-raw` did not read the vision delay, and its console line had no late frame count.

Task 2.5 (2026-12-11): the first run with groups 1 and 2 failed. The recording had 1533 frames and 47.9 s of audio, because the simulated microphone runs in real time and the camera waited for the slow vision thread. The replay heard the next scenario shot after the last frame and gave a `not_aiming` sound event that `truth.json` does not have. A first fix cut the audio at the last frame in the writer; the owner rejected it, and task 2.6 (design D7) replaces it.

Task 2.6 (2026-12-11): with the microphone paced by the camera clock and no audio cut, the record_raw tests passed 3 of 3. Each slow recording had 1504 frames (15.03 s span) and 724 224 audio samples (15.088 s), so the audio span is 0.058 s longer than the frame span. The tap and the writer moved to `recording/writer.rs` to keep `recording.rs` near the file size rule.
