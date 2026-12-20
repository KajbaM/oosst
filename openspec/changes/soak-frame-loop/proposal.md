## Why
On a Raspberry Pi 4 the 30 min soak at 100 fps had 2285 pipeline drops (`raspberry-pi-station` task 1.1). The cause was the simulated camera, not the station: its two `sim-render` threads used about 92 % CPU each to render and encode the frames. A real camera does not use the host CPU to make a frame. Thus the soak measured the simulator. On 2026-12-20 the project owner chose a soak source that costs less CPU (frames rendered once and played in a loop), and a real-camera run as the acceptance test of NFR-PERF-010.

## What Changes
- New scenario field `camera.frame_loop` (frames, default 0, at most 1000). With n frames, the simulated camera plays the n frames from the hold start of the first shot in the hold and the follow-through of each shot. In the other phases it delivers frame 0, where the target is not in the frame. It renders each of these frames once and keeps them.
- The loop follows the phase of each shot, so the aim leaves the target between the shots. The episode rule of the session then accepts each shot (`not_aiming` refused all shots after the first with a loop that always held the target).
- The soak sets `camera.frame_loop` to 1 s of frames (`OOSST_SOAK_FRAME_LOOP`; 0 renders each frame as before).
- The simulator status has `camera.frames_rendered` and `camera.frame_loop` (A10).
- FR-SIM-001 gets the scenario "Frame loop for load tests".

## Impact
Capabilities: simulator (FR-SIM-001). Code: `crates/oosst-core/src/simulator/scenario.rs`, `trajectory.rs`, `crates/oosst-station/src/sim/camera.rs`, `sim/mod.rs`, `crates/oosst-station/tests/soak.rs`. Docs: `docs/design/19` §2.7 and §4.4. The ground truth does not describe the frames of a loop, so a test that compares shots with the ground truth does not use the loop. No change to the protocol or the stored data. The scenario format gets an optional field with a default, so each existing scenario file stays valid.
