# Proposal

## Why

60 requirements still have the migration placeholder scenario ("the result satisfies the requirement text above"), so they cannot be checked (spec-consolidation phase 2, NFR-MAIN-005). This batch replaces the placeholders of the `capture` capability with concrete requirement text and scenarios that the existing tests and code show. The scenarios use the values that the tests check.

## What Changes

- Concrete requirement text and scenarios for FR-CAP-001 to FR-CAP-012. The placeholder scenario keeps its name (an OpenSpec MODIFIED block cannot drop a scenario) with concrete WHEN and THEN lines. The other existing scenarios of these requirements stay as they are.
- Each new scenario names its test file. The tests are in:
  - `crates/oosst-core/src/devices/identity.rs`, `devices/bandwidth.rs`, `devices/rate.rs`, `vision/luma.rs`, `vision/tracker_tests.rs`, `audio/clock.rs`, `simulator/scenario_tests.rs`;
  - `crates/oosst-station/src/camera/sysfs.rs`, `camera/nodes.rs`, `camera/bandwidth.rs`, `camera/frame_time.rs`, `camera/platform.rs`, `camera/luma.rs`, `camera/controls.rs`, `camera/devices.rs`, `sim/mod.rs`, `sim/camera.rs`, `sim/controls.rs`, `cli.rs`, `audio_tests.rs`;
  - `crates/oosst-station/tests/equipment_api.rs`, `device_recovery.rs`, `simulator_pipeline.rs`;
  - `web/src/deviceBanners.test.ts`, `web/e2e/devices.spec.ts` and `web/e2e/live.spec.ts`.
- No requirement of this capability keeps its placeholder.
- These parts need hardware or Windows (`openspec/GAPS.md`, "Gaps that need hardware"). No scenario covers them:
  - FR-CAP-001, FR-CAP-005: Windows enumeration and KS controls (deferred, Q-PLAT-2). The requirement text of FR-CAP-005 keeps "Windows KS". The V4L2 control query on a real camera has no test; the tests use the simulated camera and the control rules.
  - FR-CAP-002: the MJPEG bandwidth estimate and the `ENOSPC` path on a real camera.
  - FR-CAP-008: unplug tests with the real camera and microphone (Q-CAP-3, Q-CAP-4). The scenarios use the simulator faults.
  - FR-CAP-009: a stream that PipeWire moves to another source.
  - FR-CAP-010: the audio clock residual on hardware.
- `LIMIT` in `xtask/src/placeholders.rs` goes from 59 to 47 (the count was 59 at the archive). The task brief gave 61, but commit `caa4ce7` lowered `LIMIT` to 60 before this change.

No behaviour change.

## Findings

These findings do not change a test or a tolerance. They need a human decision or a later change.

- FR-CAP-002: `openspec/GAPS.md` records that the fallback mode is MJPG 640×480 at 30 fps, and a camera without a 30 fps mode does not open.
- FR-CAP-003: `08` §1 names the pipeline drop counter `frames_dropped_pipeline`. The station counts `pipeline_drops` and `driver_gaps` (`crates/oosst-station/src/camera/platform.rs`), but no test checks these counters. The test checks only that the queue reports each drop. `openspec/GAPS.md` records that the arrival-to-frame-time difference is not in the diagnostics. No test checks that the exposure is read at most once per second.
- FR-CAP-004: `08` §2 gives a budget of 1.5 ms for the MJPEG luma decode at 640×480. No test checks this time.
- FR-CAP-006: `13` §7.1 needs a per-control debounce with independent timers and an amber mark for a read-back mismatch. `web/src/CameraControls.tsx` has both (debounce 180 ms), but no test checks the debounce or the mismatch mark. The requirement text keeps both.
- FR-CAP-007: `16` §4.7 gives the control key as the V4L2 control name in snake_case plus the numeric id. The station stores the numeric id only (for example `10094850`). `16` §4.7 also needs a read-back after the re-apply with a mismatch report in the UI. The station collects re-apply errors, but no test checks a mismatch report.
- FR-CAP-008: `14` §10 needs a retry every 1 s. No test checks the retry interval.
- FR-CAP-010: `09` §2.1 says the residual should be ≤ 0.5 ms. The core test with ±1 ms uniform jitter accepts a residual below 650 µs (the jitter alone has an RMS of 577 µs). `openspec/GAPS.md` gives a 5 ms residual for the hardware check, which is 10 times the `09` §2.1 value.
- FR-CAP-012: `13` §2 colours the footer fps amber below `fps_warn_pct` and red below 50 %, over the newest 5 s. The warning uses a 2 s window. No test checks the footer colours.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `capture`: the requirements above (MODIFIED).

## Impact

- `openspec/specs/` (after the archive) and `xtask/src/placeholders.rs`. No code change.
