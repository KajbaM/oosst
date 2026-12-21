## MODIFIED Requirements

### Requirement: FR-DATA-001 SQLite library with versioned schema and tested migrations
The station SHALL keep the library in one SQLite database with `PRAGMA application_id` `0x4F4F5354` and the schema version in `PRAGMA user_version`, SHALL migrate an older library forward in one transaction per version after a pre-migration backup, and SHALL refuse an unrelated or newer database without a change.

Priority: M (Must) · Milestone: M4 · Ref: 16 §4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station opens the version-1 fixture library of the first release
- **THEN** it writes `backups/pre-migration-v1.db` next to the library, migrates the library to the latest schema version with one `schema_migration` row per version, `PRAGMA integrity_check` is `ok`, and the reads give the sessions, shots and traces of the fixture

#### Scenario: Unrelated or newer database
- **WHEN** the station opens a SQLite file with other tables and no OOSST application id, or a library with a `user_version` above the latest version of the build
- **THEN** it refuses the file with a message that says "unrelated" or "Install a newer station", and the file does not change

#### Scenario: Calibration tables are added by migration
- **WHEN** the station opens a library at the previous schema version
- **THEN** a transactional migration adds calibration_profile, calibration_version and calibration_event, and the migration test passes on the previous-version fixture

#### Scenario: The migration to version 13 keeps the shots
- **WHEN** the station opens a library of schema version 12 with ended, recovered and running sessions, and one session has a shot without a shot row
- **THEN** it writes `backups/pre-migration-v12.db`, each session with all shot rows has an empty shot list in its session row, the session with the missing shot row keeps its shot list, each read gives the same sessions, shots, totals and shot details as before the migration, and the import of a version-12 `.oosst` file gives the same session as before
