# Proposal: replay-determinism

## Why

`oosst-station replay` gives other shot decisions when the CPU is busy. It plays a dataset in real time through the live pipeline, and the live pipeline drops frames under load by design (A4). A dropped run of frames breaks the G4 tracking window, and a shot becomes `not_aiming`. `fr_data_009_replay_emits_the_shots_and_repeats_within_tolerance` failed for this reason on Ubuntu in CI on 2026-12-02 and 2026-12-03 (runs 47001298267 and 47096785390). The failure blocks `ci-release-process` task 2.1, and the golden gate (`cargo xtask golden`) has the same risk. A replay is a test tool, not a live capture, so its result must depend only on the dataset.

## What Changes

- In a replay, the camera hand-off from capture to vision waits for free space instead of overwriting the oldest frame. The dataset microphone waits for free space in the audio sample ring instead of overwriting it. Live capture and the simulator keep drop-oldest (A4).
- In a replay, the shot decision timeout (`DecisionTiming::due`) runs on the data clock, which is the time of the newest processed frame, and not on the wall clock. After the last frame of the dataset, it runs on the wall clock, so a dataset that ends early still gives a decision.
- `replay` counts the dropped frames, the dropped audio samples and the decisions forced by a timeout. It writes the counts to the console, and it exits with an error when a frame or an audio sample was dropped (A10).
- A test hook delays the vision worker of a replay (`OOSST_REPLAY_VISION_DELAY_US`, read only in replay mode), so a test can replay under a slow pipeline. A replay with the delay gives the same decisions as a replay without it.
- docs/19 §3.2 and docs/14 (rule A4) state that a replay is not a real-time path.
- Added 2026-12-03 (project owner, option 2 of the task notes): the simulated camera renders its frames ahead of time on more than one worker thread. The record step of the FR-DATA-009 test (`record-raw --simulate`), `fr_cap_011` and the 250 fps soak then do not lose frames because one thread cannot render and encode a frame in one frame period. The simulated camera keeps the skip rule of a late camera, and the frames do not change.

Not a breaking change. The `oosst.expected.v1` format does not change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `data-storage`: FR-DATA-009. A replay does not drop data, its decisions do not depend on the CPU load, and a replay that loses data fails.
- `capture`: FR-CAP-011. A new scenario: the simulated camera renders ahead on worker threads, so a render time longer than the frame period does not make late frames.

## Out of scope

- The drop-oldest hand-off of the live pipeline (A4). `fr_cap_011` and the soak keep it; the render-ahead camera (added 2026-12-03) removes only the frames that the simulated camera itself skipped. Pipeline drops of the vision thread under load (NFR-PERF-001, 1050 in the 2 h soak) need their own change.
- A replay faster than real time. The replay keeps the real-time pacing of the dataset; it only stops dropping data when the pipeline is late.

## Impact

- `crates/oosst-station/src/camera/platform.rs` (capture hand-off), `src/sim/microphone.rs` and `src/audio.rs` (sample ring in replay), `src/shot_decision.rs` (data clock), `src/recording.rs` (counts and exit status), `src/sim/` (replay flag).
- `crates/oosst-station/tests/replay.rs` (a test with the vision delay).
- `crates/oosst-station/src/sim/camera.rs` and a new `src/sim/render_ahead.rs` (the render workers).
- docs/19 §3.2, docs/14 rule A4.
- No change to `oosst-core`, the protocol, the settings or the stored data.
