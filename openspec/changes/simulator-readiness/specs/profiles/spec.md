## MODIFIED Requirements

### Requirement: FR-PRO-003 Readiness checklist on Home (camera, mic, calibration, disk)
The station SHALL decide the camera, microphone, target calibration and disk space items, each `ok`, `warn` or `fail`. The top-bar indicator SHALL show the worst status and open the checklist as a popover. An item that is not ready SHALL tell the next step and link to its settings group. A failed item SHALL give one Live banner line, but not while the start guide shows (FR-UI-010).

Priority: S (Should) · Milestone: M6 · Ref: 13 §3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a station with the simulated camera and microphone and a new library answers `GET /api/v1/readiness?target_id=issf_10m_air_pistol` (`crates/oosst-station/tests/readiness.rs`)
- **THEN** the camera and the microphone are `ok` with the simulated device ids, and the calibration is `ok` with `simulated` true

#### Scenario: Calibration of a simulated camera
- **WHEN** the scenario has no calibration (`camera.calibrated` false), or the check asks for a target that is not the target of the scenario (`crates/oosst-station/tests/readiness.rs`)
- **THEN** the calibration is `fail` with the warning `missing`

#### Scenario: Disk space
- **WHEN** the free space of the library folder is compared with `storage.min_free_mb` (default 1024), and the limit is then set above the free space
- **THEN** the disk item is `ok` for free space at or above the limit and `fail` below it (`crates/oosst-core/src/readiness.rs`, `crates/oosst-station/tests/readiness.rs`)

#### Scenario: Deleted sessions give space
- **WHEN** the library has pages without data after a delete of sessions (`crates/oosst-station/tests/readiness.rs`)
- **THEN** `free_bytes` of the disk item is the free space of the disk and `reusable_bytes` together

#### Scenario: Indicator shows the worst status
- **WHEN** no session runs and the four items are `ok`, then the calibration is `warn`, then the microphone is `fail` (`web/src/readiness.test.ts`, `web/e2e/readiness.spec.ts`)
- **THEN** the top-bar indicator shows "Ready" at the level `ok`, then "Check" at the level `warn`, then "Not ready" at the level `error`; while a session runs, it shows the input source (camera or simulator) and opens no popover

#### Scenario: Checklist in the Live view
- **WHEN** the last session is `ended` and the user selects the readiness indicator in the top bar (`web/e2e/readiness.spec.ts`)
- **THEN** a popover asks the station for the target of the last session and shows the four items with their status, Escape or a click outside closes it, and the Live view shows no readiness card

#### Scenario: Next step and settings link
- **WHEN** an item is not ready (`web/src/readiness.test.ts`, `web/e2e/readiness.spec.ts`, `web/src/settingsGroups.test.ts`)
- **THEN** its line in the popover tells the next step, for example "Only 61 of 100 fps. Lower the frame rate or the exposure.", and its "Open settings" button opens the Settings view at the group that fixes it (camera: Camera, microphone: Sound, calibration: Calibration, disk: Station); an `ok` item has no button

#### Scenario: One banner line for a failed item
- **WHEN** no session runs and the microphone item is `fail`, then the camera item is also `fail`, then only the calibration item is `warn` (`web/e2e/readiness.spec.ts`)
- **THEN** the Live view shows one banner line with the next step of the microphone and one "Open settings" button that opens Sound, then one line for the camera with "+1 more", then no readiness line

#### Scenario: No second Open settings
- **WHEN** the calibration item is `fail` and the station also shows the calibration banner of FR-UI-004 (`web/e2e/readiness.spec.ts`)
- **THEN** the Live view shows one line for the calibration with one "Open settings" button

#### Scenario: The cause of a device error
- **WHEN** a connected microphone or camera gives no data and the station has the reason, for example the Windows privacy setting blocks the microphone (`crates/oosst-station/src/readiness_api.rs`, `web/src/readiness.test.ts`)
- **THEN** the item is `fail`, its `error` has the reason, and its line shows "OOSST cannot use the microphone." and the reason; a device that is not connected has no `error`, and its line tells the user to connect it again

#### Scenario: An idle microphone
- **WHEN** no capture ran since the start of the station and the selected microphone is connected, then not connected, then the user stopped the capture (`crates/oosst-station/src/readiness_api.rs`, `web/src/readiness.test.ts`)
- **THEN** the item is `ok` with "Selected. It opens when a session starts.", then `fail` with "The microphone is lost. Connect it again.", then `warn` with "The sound capture is stopped. Start it in Settings."
