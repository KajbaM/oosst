## MODIFIED Requirements

### Requirement: NFR-PERF-001 250 fps without pipeline drops
The station SHALL sustain the camera frame rate up to 250 fps at 640×480 in track mode with 0 pipeline drops over 10 minutes on the reference laptop. A simulated MJPEG camera at 250 fps SHALL run with 0 pipeline drops for the soak duration.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the ignored test `nfr_rel_002_soak_memory_drops_and_latency_stay_bounded` runs in release mode on the idle development host with `OOSST_SOAK_SECONDS` 7200, on `basic_ap10.json` (MJPEG 640×480) at 250 fps with 2 WebSocket clients (the release reference, `RELEASING.md`)
- **THEN** `camera.performance.pipeline_drops` of `GET /api/v1/diagnostics` is 0 at the end

### Requirement: NFR-PERF-004 Station resident memory ≤ 300 MB in steady state
The station SHALL keep its resident memory at or below 300 MB in steady state. The resident memory SHALL grow by 50 MB or less over a 2-hour session.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the soak (`crates/oosst-station/tests/soak.rs`) runs a simulated camera session at 250 fps with two clients, after a warm-up
- **THEN** the resident memory (`VmRSS`) at the start and at the end of the soak is at most 307 200 kB, and it grows by less than 51 200 kB

#### Scenario: Nightly 2-hour soak
- **WHEN** the nightly workflow runs the soak with `OOSST_SOAK_SECONDS=7200` and `OOSST_SOAK_FPS=100` in release mode
- **THEN** the same limits apply over the 2 hours
