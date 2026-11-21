# Data Storage Specification

## Purpose
Requirements for data storage. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: FR-DATA-001 SQLite library with versioned schema and tested migrations
The system SHALL satisfy this requirement: SQLite library with versioned schema and tested migrations.

Priority: M (Must) · Milestone: M4 · Ref: 16 §4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Calibration tables are added by migration
- **WHEN** the station opens a library at the previous schema version
- **THEN** a transactional migration adds calibration_profile, calibration_version and calibration_event, and the migration test passes on the previous-version fixture

### Requirement: FR-DATA-002 Continuous persistence
The system SHALL satisfy this requirement: Continuous persistence: shots immediately, streams ≤ 1 s.

Priority: M (Must) · Milestone: M4 · Ref: 16 §1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-DATA-003 Stream kinds aim.v1, audio.env.v1 and sys.perf.v1 stored in chunks
The system SHALL satisfy this requirement: Stream kinds `aim.v1`, `audio.env.v1` and `sys.perf.v1` stored in chunks.

Priority: M (Must) · Milestone: M4 · Ref: 16 §5 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Audio envelope and perf streams are stored
- **WHEN** a session records with audio on
- **THEN** the library stores audio.env.v1 at 500 Hz and sys.perf.v1 in chunks of at most 1 s, and replay reads them back bit-exact

### Requirement: FR-DATA-007 Recompute job for derived data, with a version stamp
The system SHALL satisfy this requirement: Recompute job for derived data, with a version stamp.

Priority: M (Must) · Milestone: M6 · Ref: 16 §6 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Recompute follows the calibration timeline
- **WHEN** the recompute job runs on a session with two calibration versions
- **THEN** each aim sample and shot is recomputed from raw detections with the version in force at its time, and the results carry the core version stamp

### Requirement: FR-DATA-009 record-raw and replay tools for datasets
The system SHALL satisfy this requirement: `record-raw` and `replay` tools for datasets.

Priority: M (Must) · Milestone: M6 · Ref: 19 §3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-DATA-005 Import .oosst with conflict handling (transactional)
The station SHALL import a `.oosst` session file in one transaction: a new session is added with its missing dependencies, an identical session changes nothing, and a different session with the same id is replaced only after the user confirms it.

Priority: M (Must) · Milestone: M8 · Ref: 16 §7 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: New session
- **WHEN** the user imports a `.oosst` file of a session that the library does not have
- **THEN** the session is in the History list with all its shots, traces and metrics, and its shooter, equipment profile, calibration profile and custom target are added when the library does not have them

#### Scenario: Identical session
- **WHEN** the user imports a file of a session that the library has with the same content
- **THEN** nothing changes and the answer has `"status": "identical"`

#### Scenario: Conflict
- **WHEN** the user imports a file of a session that the library has with other content
- **THEN** the station answers 409 `conflict` with both titles and start times, and the History view asks "Replace" or "Cancel"; Replace imports again with `on_conflict=replace` and the stored session is replaced

#### Scenario: Refused file
- **WHEN** the file is not an OOSST library, has a newer schema version, or does not hold exactly one session
- **THEN** the station answers 400 and the library does not change

#### Scenario: Transaction
- **WHEN** a write fails in the middle of an import
- **THEN** the library has none of the rows of the file
