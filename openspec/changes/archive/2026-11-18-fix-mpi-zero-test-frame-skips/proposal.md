# Proposal

## Why

The station test `fr_cal_010_at_cal_06_wizard_mpi_zero_through_the_station` fails in some runs. Often one of the three MPI zero shots does not get to the wizard, and the test times out after 30 s.

The cause is in the test setup, not in the shot pipeline:
- The simulated camera renders each frame in real time (docs/19 §4.3). At 100 fps and 640×480 px, a frame takes about 2.7 ms to render during the hold and up to 23 ms while the aim moves fast (motion blur with up to 16 positions). The frame period is 10 ms.
- When the camera thread is more than 3 frames late, it skips to the current frame. It skips 4 or more frames at a time. The gap is 50 ms or more, which is longer than the automatic `trace.gap_break_ms` of 40 ms at 100 fps.
- On an idle machine, the skips occur only when the aim leaves or enters the camera view. They come at least 0.65 s before the 300 ms G4 window of each shot. Under CPU load, the slow periods are longer and skips also occur during the hold.
- A skip in the 300 ms before a shot makes G4 reject the shot with `not_aiming` and the message "Need 300 ms of continuous tracking before trigger" (docs/09 §5, FR-SHOT-004).

Evidence: with 11 busy CPU loops on a 22-thread machine, 5 of 24 runs failed. The station logged the G4 rejection, and the simulator reported 52 to 226 late frames. On an idle machine, every run had 16 late frames at the four exits and entries.

The station is correct. G4 must reject a shot when tracking breaks for longer than the gap break. The station processes a frame in about 0.7 ms, so a real camera does not lose frames in this way. The defect is that the test needs a simulated camera that renders 640×480 px at 100 fps in real time. The spec does not promise this.

## What Changes

- The test uses the `cal_shots` scenario at 50 fps and 320×240 px. The wizard e2e tests use the same light variant (`web/e2e/wizard.spec.ts`, `light()`) for the same reason.
- The test keeps every assertion and every tolerance. The bundled `testdata/scenarios/cal_shots.json` does not change.

Requirement ids: FR-CAL-010, AT-CAL-06 (test only). FR-SHOT-004 (G4) is not changed.

Out of scope:
- Faster frame rendering in the simulator (for example, parallel rendering of the frame patch). It would make the 100 fps scenarios usable on a loaded machine. It is a separate change.
- The other station tests that use 100 fps scenarios. They do not need G4 and do not fail in this way.
- A simulator clock that does not follow the wall clock. That needs a spec change (docs/19 §4.5).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. No requirement changes. The change sets `skip_specs: true`.

## Impact

- `crates/oosst-station/tests/calibration_wizard.rs`: the MPI zero test writes and uses a light copy of the scenario.
- No product code, protocol, storage or spec change.
