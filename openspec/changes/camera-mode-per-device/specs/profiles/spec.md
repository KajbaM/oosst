# Profiles: delta of camera-mode-per-device

## MODIFIED Requirements

### Requirement: FR-PRO-002 Equipment profiles
The station SHALL store equipment profiles with the gun type, the camera identity, mode and control values, the detection settings, the audio settings, the live and the dry fingerprint and the projectile override, and SHALL apply the current profile to each new session. The gun type SHALL give the fire mode of live shots.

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
