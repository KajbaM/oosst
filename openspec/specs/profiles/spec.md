# Profiles Specification

## Purpose
Requirements for profiles. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: FR-PRO-001 Shooter profiles (create, edit, archive)
The system SHALL satisfy this requirement: Shooter profiles (create, edit, archive).

Priority: M (Must) · Milestone: M5 · Ref: 16 §4.1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Create and archive a shooter
- **WHEN** the user creates a shooter, edits it and archives it
- **THEN** the shooter is stored in the shooter table, an archived shooter is hidden from the New session dialog and its sessions stay readable

### Requirement: FR-PRO-002 Equipment profiles (camera, detection, audio, fingerprints,…
The system SHALL satisfy this requirement: Equipment profiles (camera, detection, audio, fingerprints, projectile override).

Priority: M (Must) · Milestone: M6 · Ref: 16 §4.1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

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
