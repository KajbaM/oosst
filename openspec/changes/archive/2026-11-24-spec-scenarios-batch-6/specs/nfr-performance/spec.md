## MODIFIED Requirements

### Requirement: NFR-PERF-001 Sustain the camera's frame rate up to 250 fps at 640×480 in track…
The station SHALL sustain the camera frame rate up to 250 fps at 640×480 in track mode with 0 pipeline drops over 10 minutes on the reference laptop. A simulated MJPEG camera at 250 fps SHALL run with 0 pipeline drops for the soak duration.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the nightly workflow runs the ignored test `nfr_rel_soak_memory_drops_and_latency_stay_bounded` in release mode with `OOSST_SOAK_SECONDS` 7200, on `basic_ap10.json` (MJPEG 640×480) at 250 fps with 2 WebSocket clients
- **THEN** `camera.performance.pipeline_drops` of `GET /api/v1/diagnostics` is 0 at the end

### Requirement: NFR-PERF-002 Vision processing per frame (track mode, cascade)
Vision processing per frame in track mode with the cascade, including the MJPEG luma decode, SHALL take p50 ≤ 1.5 ms and p95 ≤ 2.5 ms on the reference laptop. `cargo xtask bench` SHALL check each `08` §9 stage against its budget scaled by the calibration factor.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** `cargo xtask bench` runs `crates/oosst-core/benches/budgets.rs` in release (on demand and in the nightly workflow)
- **THEN** the stage `end_to_end_track` (MJPEG decode + tracker with the cascade) is checked against p50 1.5 ms and p95 2.5 ms, each multiplied by f = t_calib / `T_REF_CALIB_US`, and the command fails and names each stage over its budget

#### Scenario: Other stages
- **WHEN** `cargo xtask bench` runs
- **THEN** it also checks the luma extraction (0.8 ms / 1.5 ms), the track-mode detection (0.5 ms / 1.0 ms), the acquire-mode detection with and without the D3 fallback (2.5 ms / 6 ms) and the gating, prediction and transform (0.05 ms / 0.1 ms)

#### Scenario: Calibration factor
- **WHEN** the calibration kernel takes half of `T_REF_CALIB_US`
- **THEN** each budget is halved, and a p50 or a p95 above the halved budget fails the check with the stage name

### Requirement: NFR-PERF-005 UI live-target rendering ≤ 4 ms per frame at 60 Hz on the reference…
UI live-target rendering SHALL take ≤ 4 ms per frame at 60 Hz on the reference laptop, and SHALL give ≥ 30 fps on a 2019-class tablet. The trace layer SHALL append new points without a redraw of the whole trace in most frames.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the browser test streams 4 s of 100 Hz aim samples in real time to the live view (`web/e2e/ui.spec.ts`)
- **THEN** the canvas has 400 trace points, more than 50 frames are drawn, the p95 draw time is at most 4 ms, and more frames are incremental than full
