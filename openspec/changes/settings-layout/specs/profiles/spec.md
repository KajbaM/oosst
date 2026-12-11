## MODIFIED Requirements

### Requirement: FR-PRO-003 Readiness checklist on Home (camera, mic, calibration, disk)
The Live view SHALL show a readiness checklist when no session runs: camera, microphone, calibration of the target and disk space, each `ok`, `warn` or `fail`. The station SHALL decide each item. An item that is not ready SHALL tell the next step and link to the settings group that fixes it.

Priority: S (Should) · Milestone: M6 · Ref: 13 §3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a station with the simulated camera and microphone and a new library answers `GET /api/v1/readiness?target_id=issf_10m_air_pistol` (`crates/oosst-station/tests/readiness.rs`)
- **THEN** the camera and the microphone are `ok` with the simulated device ids, and the calibration is `fail` with the warning `missing`

#### Scenario: Disk space
- **WHEN** the free space of the library folder is compared with `storage.min_free_mb` (default 1024), and the limit is then set above the free space
- **THEN** the disk item is `ok` for free space at or above the limit and `fail` below it (`crates/oosst-core/src/readiness.rs`, `crates/oosst-station/tests/readiness.rs`)

#### Scenario: Checklist in the Live view
- **WHEN** the last session is `ended` and the Live view opens (`web/e2e/readiness.spec.ts`)
- **THEN** the checklist asks the station for the target of the last session and shows the four items with their status

#### Scenario: Next step and settings link
- **WHEN** an item is not ready (`web/src/readiness.test.ts`, `web/e2e/readiness.spec.ts`, `web/src/settingsGroups.test.ts`)
- **THEN** its line tells the next step, for example "Only 61 of 100 fps. Lower the frame rate or the exposure.", and its "Open settings" button opens the Settings view at the group that fixes it (camera: Camera, microphone: Sound, calibration: Calibration, disk: Station); an `ok` item has no button
