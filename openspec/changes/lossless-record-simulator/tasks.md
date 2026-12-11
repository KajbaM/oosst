# Tasks

## 1. Test first

- [ ] 1.1 Write `fr_data_009_simulated_recording_with_a_slow_pipeline_loses_no_data` in `crates/oosst-station/tests/record_raw.rs`: `record-raw --simulate accuracy_ap10.json --duration 15` with `OOSST_REPLAY_VISION_DELAY_US=30000`; then a replay of the dataset. Check the scenario "Simulated recording with a slow pipeline" of the delta spec. Verify: the test fails before group 2 and names the frame count and `complete`.

## 2. Lossless simulated recording

- [ ] 2.1 Record mode in `SimDevices` (design D1), set only by `record-raw --simulate`. Unit test: a live session and `replay` do not have it. Verify: `cargo test -p oosst-station sim::`.
- [ ] 2.2 The sensor delivers each frame in record mode, with the scenario time as the arrival time (design D2). Unit test: a sensor that is 10 frames late delivers each index in order with 0 `frames_late`; without record mode it still skips and counts. Verify: `cargo test -p oosst-station sim::camera`.
- [ ] 2.3 Lossless hand-off and taps (design D3): `SimCamera::lossless()` in record mode, the lossless flag of `RecorderTap` with the wait count, and the microphone that waits for ring space. Unit tests: a lossless tap with a slow writer loses no frame and no sample and counts the waits; a normal tap still drops the oldest and counts it; a stop ends a wait. Verify: `cargo test -p oosst-station recording::`.
- [ ] 2.4 End on the data with the safety limit (design D4). Unit test of the end decision: the newest frame time and the audio count before and after the end of the duration; the safety limit gives `complete: false` with the reason. Verify: `cargo test -p oosst-station recording::`.
- [ ] 2.5 The vision delay hook for each lossless source (design D5). Verify: the test of 1.1 passes.

## 3. Verification and documentation

- [ ] 3.1 Run `fr_data_009_replay_emits_the_shots_and_repeats_within_tolerance`, `fr_data_009_replay_with_a_slow_pipeline_gives_the_same_decisions` and the test of 1.1 10 times each under the load of `replay-determinism` task 1.1 (44 busy loops on 22 cores). Verify: 30 of 30 pass; write the frame counts into the task notes.
- [ ] 3.2 Run `cargo xtask golden`. Verify: `synthetic_ap10_steady` passes without a change of `expected.json`.
- [ ] 3.3 Update docs/14 principle 3 and docs/19 §3.2 (design D6), and the record step entry of `openspec/GAPS.md` ("Flaky tests"). Verify: `cargo xtask links` and `openspec validate --all --strict` pass.
- [ ] 3.4 Run `cargo xtask ci`, `cargo xtask web`, the full e2e suite and the Windows clippy. Verify: all pass, except the flakes that `openspec/GAPS.md` lists.

## Task notes

<!-- Frame counts of 3.1. -->
