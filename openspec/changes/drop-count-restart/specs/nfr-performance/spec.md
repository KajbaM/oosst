## MODIFIED Requirements

### Requirement: NFR-PERF-001 250 fps without pipeline drops
The station SHALL sustain the camera frame rate up to 250 fps at 640×480 in track mode with 0 pipeline drops over 10 minutes on the reference laptop. A simulated MJPEG camera at 250 fps SHALL run with 0 pipeline drops for the soak duration.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the nightly workflow runs the ignored test `nfr_rel_002_soak_memory_drops_and_latency_stay_bounded` in release mode with `OOSST_SOAK_SECONDS` 7200, on `basic_ap10.json` (MJPEG 640×480) at 250 fps with 2 WebSocket clients
- **THEN** `camera.performance.pipeline_drops_since_station_start` of `GET /api/v1/diagnostics` is 0 at the end

#### Scenario: A reconnect does not hide drops
- **WHEN** the camera pipeline loses 4 frames, and the camera then disconnects and connects again
- **THEN** `camera.performance.pipeline_drops` is 0 after the new start, and `camera.performance.pipeline_drops_since_station_start` is 4

