## MODIFIED Requirements

### Requirement: FR-UI-001 Top bar and footer contents with warning thresholds
The UI SHALL show a top bar with the connection status and the role, and a station status footer on every view with items that include the clients, recording, camera rate, processing rate, CPU, microphone, tracking quality, drops, latency and calibration age, each with a warning level from the `ui.footer.*` thresholds.

Priority: M (Must) · Milestone: M5 · Ref: 13 §2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the diagnostics give 90 % valid tracker frames, dropped frames, 80 ms vision time, a camera at 100 fps and a calibration that is 20 days old
- **THEN** the footer shows the tracking item "90.0%" at the level `warn`, the camera rate at `ok`, the drops at `warn`, the latency at `error` (above `ui.footer.latency_warn_ms` 60 ms) and the calibration age "20 d" at `warn`, and the footer stays visible on the Diagnostics view

#### Scenario: Simulator tracking quality
- **WHEN** a simulator session sends a continuous live trace
- **THEN** the tracking item shows "100.0%" at the level `ok`

#### Scenario: Role badge
- **WHEN** a client connects
- **THEN** the top bar shows the connection status and the role badge `owner`, `coach` or `viewer` from `welcome.data.role`

#### Scenario: Input of the session
- **WHEN** a camera session, a simulator session or no session is open (`web/src/StatusFooter.test.tsx`)
- **THEN** the footer shows "CAMERA · LIVE AIM" for the camera session, "SIMULATED AIM TRACE" for the simulator session, and neither of them without a session
