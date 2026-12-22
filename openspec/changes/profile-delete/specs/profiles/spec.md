# Profiles delta: profile-delete

## MODIFIED Requirements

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

### Requirement: FR-PRO-002 Equipment profiles
The station SHALL store equipment profiles with the gun type, the camera identity, mode and control values, the detection settings, the audio settings, the live and the dry fingerprint and the projectile override, and SHALL apply the current profile to each new session. The gun type SHALL give the fire mode of live shots. The station SHALL delete a profile only when it is not the current profile, and no session and no calibration version uses it.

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

#### Scenario: Delete an equipment profile that nothing uses
- **WHEN** a client sends `DELETE /api/v1/equipment/{id}` for a profile without a session, for the current profile, for a profile with a session, and for a profile with a calibration version (`crates/oosst-station/tests/equipment_api.rs`, `crates/oosst-station/src/history/profile_delete.rs`)
- **THEN** the station answers 204 for the first one and 409 `conflict` for each other one, and each other profile stays

#### Scenario: Sessions without an equipment id
- **WHEN** a stored session has no `equipment_id` and a client deletes the default profile (`crates/oosst-station/src/history/profile_delete.rs`)
- **THEN** the default profile stays, because the session uses it
