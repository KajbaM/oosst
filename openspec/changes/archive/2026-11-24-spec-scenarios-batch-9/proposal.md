# Proposal

## Why

47 requirements still have the migration placeholder scenario ("the result satisfies the requirement text above"), so they cannot be checked (spec-consolidation phase 2, NFR-MAIN-005). This batch replaces the placeholders of the `detection` capability with concrete requirement text and scenarios that the existing tests and code show. The scenarios use the values that the tests check.

## What Changes

- Concrete requirement text and scenarios for FR-DET-001, FR-DET-002, FR-DET-003 and FR-DET-005 to FR-DET-014. The placeholder scenario keeps its name (an OpenSpec MODIFIED block cannot drop a scenario) with concrete WHEN and THEN lines. The other existing scenarios of these requirements stay as they are.
- FR-DET-004 (D4) is not in this change. It waits for an owner decision.
- Each new scenario names its test file. The tests are in:
  - `crates/oosst-core/src/vision/d1/tests.rs`, `d1/threshold.rs`, `d2_tests.rs`, `d3_tests.rs`, `fusion_tests.rs`, `fusion_config_tests.rs`, `accuracy_tests.rs`, `select.rs`, `kalman.rs`, `tracker_tests.rs`, `gaps.rs`, `aiming.rs`, `debug_tests.rs`;
  - `crates/oosst-core/src/smoothing.rs`, `crates/oosst-core/src/trace.rs`;
  - `crates/oosst-station/src/camera/platform.rs`, `camera/debug.rs`, `session_actor/tests_runtime.rs`, `crates/oosst-station/tests/debug_channel.rs`;
  - `web/src/traceSmoothing.test.ts`, `web/src/settingsCoverage.test.ts`, `web/src/detectorParameters.test.ts`;
  - `web/e2e/live.spec.ts`, `web/e2e/ui.spec.ts` and `web/e2e/devices.spec.ts`.
- No requirement of this capability keeps its placeholder. FR-DET-004 has its placeholder still, outside this change.
- These parts need hardware (`openspec/GAPS.md`, "Gaps that need hardware"). No scenario covers them:
  - FR-DET-001, FR-DET-005: validation on real frames and real MJPEG, and on a recorded real-camera dataset. The scenarios use synthetic frames (`vision::synth`) only.
  - The `08` §9 time budgets (NFR-PERF-002). The timing probes (`timing_tests.rs`, `nfr_perf_002_d1_timing`) are ignored by default and check no limit.
- `LIMIT` in `xtask/src/placeholders.rs` goes from 47 to 34.

No behaviour change.

## Findings

These findings do not change a test or a tolerance. They need a human decision or a later change.

- FR-DET-002: `08` §4.2 step 6 gives the minimum of 12 inliers and the coverage limits 0.35 (fixed radius) and 0.6 (free radius). No test checks these limits directly. The tests check only that a partial disk with a free radius is not valid.
- FR-DET-003: `08` §4.3 gives no accuracy limit for D3. The tests accept 1 px (1.5 px for a partial disk).
- FR-DET-005: `19` §2.3 says that every detector D1 to D4 is tested. D4 is not implemented (FR-DET-004), and `d4.enabled` has a `gap` exemption in `web/src/settingsCoverage.test.ts`.
- FR-DET-009: the protocol scenarios "Spike-delay client sees continuous sequence numbers" and "Provisional client receives a retraction" stay as they are. `crates/oosst-station/src/hub_tests.rs` and `crates/oosst-station/src/ws_spike_tests.rs` test them, but the scenarios do not name these files.
- FR-DET-010: `08` §6.3 says that every gap is counted and that the footer shows the tracking quality over 10 s. That part belongs to FR-TRK-005 and is not in this requirement text.
- FR-DET-013: no test checks that a running camera pipeline uses a changed value on the next frame. The pipeline loop in `crates/oosst-station/src/camera/platform.rs` reads the settings on each frame, and the UI says "The station uses these values from the next frame.", but the tests check only the stored values and a detector built from the new settings. No test checks that `Tracker::set_config` keeps the tracking state. `08` §11 lists `preview.max_fps`, which has a `gap` exemption (no control, not read).
- FR-DET-014: `13` §7.3 needs a live per-method result (centre, radius, confidence, time in ms) on each method card, a radius stability graph of the last 10 s, and the rejection counters by reason. The Settings page shows the time and the ran, found and used shares per method, and the confidence warning. It does not show a per-method centre, radius or confidence as numbers (the debug overlay draws the candidates as vectors). `web/src/TrackingSettings.tsx` shows the rejection rates by reason, but no web test checks them. The requirement text keeps the per-method result and the counters by reason.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `detection`: the requirements above (MODIFIED).

## Impact

- `openspec/specs/` (after the archive) and `xtask/src/placeholders.rs`. No code change.
