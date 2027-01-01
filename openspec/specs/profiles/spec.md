# Profiles Specification

## Purpose
Shooter profiles, equipment profiles and the readiness checklist. Narrative: `docs/design/16-data-model-and-storage.md` §4 and `docs/design/13-ui-ux-specification.md` §3.

## Requirements

### Requirement: FR-PRO-001 Shooter profiles (create, edit, archive)
The station SHALL let the user create, edit, archive and restore shooter profiles over `/api/v1/shooters` and in Settings → Profiles, and SHALL keep archived shooters out of the default list. The station SHALL delete a shooter only when no session and no equipment profile uses it.

Priority: M (Must) · Milestone: M5 · Ref: 16 §4.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a client sends `POST /api/v1/shooters` with a name, then `PATCH /api/v1/shooters/{id}` with `archived` true, then `PATCH` with `archived` false
- **THEN** the station answers 201 with the trimmed name and the default `dominant_eye` `right`, `GET /api/v1/shooters` leaves out the archived shooter, `GET /api/v1/shooters?include_archived=true` and `GET /api/v1/shooters/{id}` still return it, and after the restore the default list has it again

#### Scenario: Invalid shooter input
- **WHEN** a client sends a shooter with an empty name, an unknown `handedness`, an unknown field or a `birth_year` of 1850, or patches a shooter id that does not exist
- **THEN** the station answers 400 `invalid_args` with `details.field` for the named field, or 404 `not_found`, and stores no shooter

#### Scenario: Create and archive a shooter
- **WHEN** the user creates a shooter, edits it and archives it
- **THEN** the shooter is stored in the shooter table, an archived shooter is hidden from the New session dialog and its sessions stay readable

#### Scenario: Delete a shooter that nothing uses
- **WHEN** a client sends `DELETE /api/v1/shooters/{id}` for a shooter without a session, for the shooter of a running session, and for the same shooter after the session ended (`crates/oosst-station/tests/shooters_api.rs`)
- **THEN** the station answers 204 and the shooter is gone, then 409 `conflict`, then 409 `conflict` with `details.sessions` 1, and the shooter with the session stays

#### Scenario: Delete button of a shooter
- **WHEN** the user selects Delete and then "Delete shooter" for a shooter that an equipment profile uses, and again after the equipment profile is deleted (`web/e2e/profileDelete.spec.ts`)
- **THEN** the section first shows the reason of the station and keeps the row, and then removes the row

#### Scenario: Names with letters outside ASCII
- **WHEN** the shooters are Tina, Črt and Ana, and a page shows a list of them (`web/src/nameOrder.test.ts`)
- **THEN** the list has Ana, Črt and Tina in this sequence, in Settings, in the New session dialog, in the session details, in the filters of History and in the start list of the hub

#### Scenario: Two browsers edit one profile
- **WHEN** the form of a shooter or of an equipment profile is open, another browser changes the notes, and the user changes the name and saves (`web/src/profileSaves.test.tsx`)
- **THEN** the page sends only the name, and the station keeps the notes of the other browser

#### Scenario: Text during a slow save
- **WHEN** the user saves a new shooter or equipment profile and changes the name before the answer of the station (`web/src/profileSaves.test.tsx`)
- **THEN** the form stays open with the new name, and the next save changes the same profile

### Requirement: FR-PRO-002 Equipment profiles
The station SHALL store equipment profiles with the gun type, the camera, detection and audio settings, the fingerprints and the projectile override, and SHALL apply the current profile to each new session. The gun type SHALL give the fire mode of live shots. The station SHALL delete a profile only when it is not the current profile, and no session and no calibration version uses it.

Priority: M (Must) · Milestone: M6 · Ref: 16 §4.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** two equipment profiles have different camera exposure, `d1.threshold` and `audio.refractory_ms`, and a client makes each profile current with `PUT /api/v1/equipment/current` before it starts a session
- **THEN** each session runs with the camera exposure, detection settings and audio settings of the current profile, and `PUT /api/v1/equipment/current` answers 409 while a session runs

#### Scenario: Settings changes go into the current profile only
- **WHEN** a client changes an equip setting with `PATCH /api/v1/settings/app`
- **THEN** the station stores the value in the current equipment profile, and the other profiles keep their values

#### Scenario: Invalid profile input
- **WHEN** a client sends an equipment profile with no name on create, an unknown `gun_type`, a `projectile_mm` of 0, or a key in `detection` or `audio` that does not belong to that group
- **THEN** the station answers 400 `invalid_args` with `details.field` set to the named field, and the Settings page refuses a projectile diameter that is not more than 0 mm and 20 mm or less before the request

#### Scenario: Equipment profile holds device settings
- **WHEN** the user saves an equipment profile
- **THEN** the profile stores the camera identity, mode and control values, the detection settings, the audio settings, the fingerprints of the fire kinds `live` and `dry` and the projectile override

#### Scenario: Selecting equipment applies its settings
- **WHEN** a session starts with an equipment profile
- **THEN** the station applies the profile camera controls, detection settings and audio settings before the first frame

#### Scenario: Gun type gives the live fire mode
- **WHEN** a live shot is accepted with an `air_rifle` profile, then with a `pistol_22` profile (`crates/oosst-station/tests/equipment_api.rs`)
- **THEN** the first shot has the fire mode `air` and the second `cartridge`, and the equipment form shows "Live shots: air" or "Live shots: cartridge" next to the gun type

#### Scenario: Selection of another camera
- **WHEN** the profile camera A has a mode and a gain, a client changes the mode and the gain of camera B, and the user then selects B, a new camera C, and A again
- **THEN** the change on B does not change the profile, the selection of B brings the last mode and gain of B into the profile, the selection of C leaves both empty, and the selection of A brings the values of A back

#### Scenario: Two profiles with the same name
- **WHEN** an imported session brought the profile "Default" of its station, and the library has its own profile "Default" (`web/src/nameOrder.test.ts`)
- **THEN** the lists of the profiles show the time of the creation after these two names, and the lists of the shooters do the same for two shooters with the same name

#### Scenario: Delete an equipment profile that nothing uses
- **WHEN** a client sends `DELETE /api/v1/equipment/{id}` for a profile without a session, for the current profile, for a profile with a session, and for a profile with a calibration version (`crates/oosst-station/tests/equipment_api.rs`, `crates/oosst-station/src/history/profile_delete.rs`)
- **THEN** the station answers 204 for the first one and 409 `conflict` for each other one, and each other profile stays

#### Scenario: Sessions without an equipment id
- **WHEN** a stored session has no `equipment_id` and a client deletes the default profile (`crates/oosst-station/src/history/profile_delete.rs`)
- **THEN** the default profile stays, because the session uses it

#### Scenario: Two changes at the same time
- **WHEN** one client changes the current profile while another client changes a detection setting (`crates/oosst-station/src/ws_calibration_tests.rs`)
- **THEN** the stored profile and the settings in use have the same values

### Requirement: FR-PRO-003 Readiness checklist on Home (camera, mic, calibration, disk)
The station SHALL decide the camera, microphone, target calibration and disk space items, each `ok`, `warn` or `fail`. The top-bar indicator SHALL show the worst status and open the checklist as a popover. An item that is not ready SHALL tell the next step and link to its settings group. A failed item SHALL give one Live banner line, but not while the start guide shows (FR-UI-010).

Priority: S (Should) · Milestone: M6 · Ref: 13 §3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a station with the simulated camera and microphone and a new library answers `GET /api/v1/readiness?target_id=issf_10m_air_pistol` (`crates/oosst-station/tests/readiness.rs`)
- **THEN** the camera and the microphone are `ok` with the simulated device ids, and the calibration is `ok` with `simulated` true

#### Scenario: Checklist on a phone
- **WHEN** the user opens the checklist at 390 px, in the Live view and in History with an ended session (`web/e2e/readiness.spec.ts`)
- **THEN** the complete popover is on the screen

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
