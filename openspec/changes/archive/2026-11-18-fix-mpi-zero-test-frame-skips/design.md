# Design

## Context

See proposal.md (Why) for the root cause. The simulated camera (`crates/oosst-station/src/sim/camera.rs`) sleeps until the due time of each frame and renders it. When it is more than `LATE_FRAMES` (3) frame periods late, it skips to the current frame and counts the skipped frames in `frames_late` (A10). G4 (`oosst_core::audio::context::aiming_context`) needs valid samples for 300 ms before the shot without a gap longer than `trace.gap_break_ms`.

## Goals / Non-Goals

**Goals:**
- The MPI zero test passes on an idle machine and on a loaded machine.
- No test assertion, tolerance or gate changes.

**Non-Goals:**
- No change to the simulator, the gates or the shot pipeline.

## Decisions

1. **Use a light copy of the scenario in the test.** The test sets `fps` to 50 and `resolution` to [320, 240] and writes the copy to its temporary folder. A frame has 4 times fewer pixels and twice the time. The wizard e2e tests already do this. The MPI zero result does not depend on the frame rate, because the aim is still at each shot.
2. **Do not change `cal_shots.json`.** docs/19 §4.4 names the bundled scenario. The core script test reads it. The e2e test already applies its own light variant.
3. **Rejected: a larger `trace.gap_break_ms` or a smaller `shot.min_tracking_before_ms` in the test.** These settings change the gate under test and only make a failure less frequent.
4. **Rejected: a product fix in the station.** The station rejects the shot as docs/09 §5 requires. A real camera does not have the render cost.
5. **Rejected for this change: faster rendering in the simulator.** It touches the core renderer and the camera thread. It is useful for the 100 fps demo scenarios, but it is larger than this fix.

## Risks / Trade-offs

- [The test no longer runs the 100 fps camera path] → Other station tests and the e2e tests run 100 fps scenarios. G4 and the gap rules have their own unit tests in the core.
- [A machine with all cores busy can still make the camera late] → Measured: with 22 busy loops on 22 threads, 5 of 5 runs passed, with at most 16 late frames. Before the fix, 1 of 2 runs failed under this load.
