# Profiles Specification

## Purpose
Requirements for profiles. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: FR-PRO-001 Shooter profiles (create, edit, archive)
The station SHALL let the user create, edit, archive and restore shooter profiles over `/api/v1/shooters` and in Settings → Profiles, and SHALL keep archived shooters out of the default list.

Priority: M (Must) · Milestone: M5 · Ref: 16 §4.1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a client sends `POST /api/v1/shooters` with a name, then `PATCH /api/v1/shooters/{id}` with `archived` true, then `PATCH` with `archived` false
- **THEN** the station answers 201 with the trimmed name and the default `dominant_eye` `right`, `GET /api/v1/shooters` leaves out the archived shooter, `GET /api/v1/shooters?include_archived=true` and `GET /api/v1/shooters/{id}` still return it, and after the restore the default list has it again

#### Scenario: Invalid shooter input
- **WHEN** a client sends a shooter with an empty name, an unknown `handedness`, an unknown field or a `birth_year` of 1850, or patches a shooter id that does not exist
- **THEN** the station answers 400 `invalid_args` with `details.field` for the named field, or 404 `not_found`, and stores no shooter

#### Scenario: Create and archive a shooter
- **WHEN** the user creates a shooter, edits it and archives it
- **THEN** the shooter is stored in the shooter table, an archived shooter is hidden from the New session dialog and its sessions stay readable

### Requirement: FR-PRO-002 Equipment profiles (camera, detection, audio, fingerprints,…
The station SHALL store equipment profiles with the camera identity, mode and control values, the detection settings, the audio settings, the fingerprints and the projectile override, and SHALL apply the current profile to each new session.

Priority: M (Must) · Milestone: M6 · Ref: 16 §4.1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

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
The system SHALL satisfy this requirement: Readiness checklist on Home (camera, mic, calibration, disk).

Priority: S (Should) · Milestone: M6 · Ref: 13 §3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above
