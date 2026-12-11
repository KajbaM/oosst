# Proposal

## Why

`record-raw --simulate` records with the simulated camera and the simulated microphone in real time. Under CPU load the simulated camera skips frames that are more than 3 frames late, the capture hand-off drops the oldest frame, and the recorder taps drop data. The recording then has gaps longer than `trace.gap_break_ms`, and G4 rejects a shot. So the FR-DATA-009 tests that record a dataset and then replay it fail under load: 11 of 20 runs passed under the load of `replay-determinism` task 1.1 on 2026-12-10. The replay itself is lossless (`replay-determinism`, archived 2026-12-11). The project owner decided on 2026-12-11 to make the simulated recording lossless too (option 1 of the `replay-determinism` task notes).

## What Changes

- `record-raw --simulate` sets a record mode on the simulated devices. Real cameras and live sessions with the simulator do not change.
- In record mode the simulated camera renders and delivers each frame of the scenario. It does not skip a late frame, and a late frame keeps its scenario time as the arrival time.
- In record mode the capture loop waits for space in the hand-off queue, as for the dataset camera of a replay.
- In record mode the simulated microphone waits for space in the sample ring, as the dataset microphone of a replay does.
- In record mode the recorder taps wait for the writer instead of dropping the oldest entry.
- The recording ends on the data: when the camera has delivered the frame at the end of the duration and the audio covers it. A safety limit (10 × the duration plus 30 s) ends it with `complete: false`.
- Test hook: `OOSST_REPLAY_VISION_DELAY_US` also applies to a lossless recording, so a test can make the pipeline slow without CPU load.
- Requirement ids: FR-DATA-009 (changed), FR-CAP-011 (unchanged: the live simulator keeps real time).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `data-storage`: FR-DATA-009. A simulated recording loses no data and does not depend on the CPU load. The scenario "Live capture keeps drop-oldest" excludes `record-raw --simulate`.

## Out of scope

- Live sessions with the simulator. `fr_cap_011_simulated_devices_give_ground_truth_shots_through_the_pipeline` and `fr_cal_010_at_cal_06_wizard_mpi_zero_through_the_station` run live sessions, not `record-raw`, so this change does not fix their flakes under load (`openspec/GAPS.md`, "Flaky tests"). A live session must keep the real-time behaviour (A4).
- `record-raw` with a real camera. It keeps drop-oldest and `complete: false` when a tap dropped data (A4).
- The pipeline drops of the soak (NFR-REL-002, NFR-PERF-001).
- The golden replay flake of the Windows 10 VM (2026-12-10, `openspec/GAPS.md`): the replay counts were 0, so it is not a record step failure.

## Impact

- `crates/oosst-station/src/sim/`: record mode in `SimDevices`, the sensor of `camera.rs`, `microphone.rs`.
- `crates/oosst-station/src/recording.rs` and `recording/writer.rs` (the tap and the writer moved there): waiting taps, the end on the data, the safety limit.
- `crates/oosst-station/src/camera.rs`, `camera/platform.rs`: the vision delay hook and the hand-off for a lossless recording.
- Tests: `crates/oosst-station/tests/record_raw.rs`, `replay.rs`, unit tests in `sim/` and `recording/writer.rs`.
- Docs: docs/14 principle 3, docs/19 §3.2.
