# Profiles Specification

## Purpose
Shooter profiles, equipment profiles and the readiness checklist. Narrative: `docs/design/16-data-model-and-storage.md` §4 and `docs/design/13-ui-ux-specification.md` §3.

## Requirements

### Requirement: FR-PRO-001 Shooter profiles (create, edit, archive)
The station SHALL let the user create, edit, archive and restore shooter profiles over `/api/v1/shooters` and in Settings → Profiles, and SHALL keep archived shooters out of the default list.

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

### Requirement: FR-PRO-002 Equipment profiles
The station SHALL store equipment profiles with the camera identity, mode and control values, the detection settings, the audio settings, the fingerprints and the projectile override, and SHALL apply the current profile to each new session.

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
- **THEN** the profile stores the camera identity, mode and control values, the detection settings, the audio settings, the fingerprints and the projectile override

#### Scenario: Selecting equipment applies its settings
- **WHEN** a session starts with an equipment profile
- **THEN** the station applies the profile camera controls, detection settings and audio settings before the first frame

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
