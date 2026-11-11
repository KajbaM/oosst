## MODIFIED Requirements

### Requirement: FR-DATA-001 SQLite library with versioned schema and tested migrations
The system SHALL satisfy this requirement: SQLite library with versioned schema and tested migrations.

Priority: M (Must) · Milestone: M4 · Ref: 16 §4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Calibration tables are added by migration
- **WHEN** the station opens a library at the previous schema version
- **THEN** a transactional migration adds calibration_profile, calibration_version and calibration_event, and the migration test passes on the previous-version fixture

### Requirement: FR-DATA-007 Recompute job for derived data, with a version stamp
The system SHALL satisfy this requirement: Recompute job for derived data, with a version stamp.

Priority: M (Must) · Milestone: M6 · Ref: 16 §6 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Recompute follows the calibration timeline
- **WHEN** the recompute job runs on a session with two calibration versions
- **THEN** each aim sample and shot is recomputed from raw detections with the version in force at its time, and the results carry the core version stamp
