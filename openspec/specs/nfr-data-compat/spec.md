# NFR Data Compatibility Specification

## Purpose
Compatibility of stored data: the library schema version, migrations, older and newer files, and the storage size of a session. Narrative: `docs/design/16-data-model-and-storage.md`.

## Requirements

### Requirement: NFR-DATA-001 Schema versioned (user_version)
The library database SHALL record its schema version in `PRAGMA user_version`, SHALL migrate only forward in numbered steps, and each migration SHALL be tested with the fixture databases of the earlier versions.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station opens the version-1 fixture `testdata/storage/history-v1.db` or the version-2 fixture `testdata/storage/history-v2.db`
- **THEN** the station migrates the library one version at a time to `LATEST_VERSION`, writes a row in `schema_migration` for each version, keeps a backup `backups/pre-migration-v<n>.db` of the fixture version `<n>`, and the library keeps all sessions, shots and aim data of the fixture

#### Scenario: Newer schema is refused
- **WHEN** the station opens a library with a `user_version` above `LATEST_VERSION`
- **THEN** the station refuses the library with a message that tells the user to install a newer station, and does not change the file

### Requirement: NFR-DATA-002 Within a major version, newer apps read older .oosst files
Within a major version, the station SHALL read an older `.oosst` file or library: it SHALL migrate it to the current schema version without data loss. The station SHALL refuse a file, a library or a stream chunk of a newer version without a change, with a message that tells the user to install a newer station or update OOSST.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station opens the version-1 library fixture; a `.oosst` file has the same schema and the same migrations (`crates/oosst-station/src/history/tests.rs`)
- **THEN** `user_version` is `LATEST_VERSION`, `schema_migration` has one row per version, `backups/pre-migration-v1.db` exists, the integrity check gives `ok`, the 2 sessions and every `aim_sample` row stay, and the running session becomes `recovered`

#### Scenario: A newer file or library is refused with a clear message
- **WHEN** the user imports a `.oosst` file with `user_version` 999, and the station opens a library with `user_version` `LATEST_VERSION` + 1 (`crates/oosst-station/tests/session_archive.rs`, `crates/oosst-station/src/history/tests.rs`)
- **THEN** the import gives 400 with a message that contains "newer station" and the session list does not change, and the library is refused with a message that contains "newer station" and its bytes do not change

#### Scenario: A newer stream chunk is refused
- **WHEN** the decoder reads an `aim.v1` chunk with the container version 2 (`crates/oosst-core/src/stream/tests.rs`)
- **THEN** it gives `UnsupportedVersion(2)` with a message that contains "update OOSST", and a bad magic, unknown flags, a non-zero reserved field and a truncated chunk give their own errors

#### Scenario: A session file of each older version
- **WHEN** the user imports a session file of each schema version from 1 to `LATEST_VERSION` − 1 (`crates/oosst-station/src/history/tests_import.rs`)
- **THEN** each import gives `imported`, the shots keep their time and position, the number of samples, episodes, streams, attachments and series is the same as after a migration of the file, and `computed_with` is the core version

#### Scenario: Upgrade from each published release
- **WHEN** the current station starts two times with the library and the settings files that the program of a published release wrote (`testdata/releases/<version>/`, `crates/oosst-station/tests/release_upgrade.rs`)
- **THEN** each session, shot, score, text, equipment profile, target, preset and calibration version is there, each changed setting has its value or is in the list of the retired settings, each other setting has its default, and the second start makes no migration

#### Scenario: A published release without a fixture
- **WHEN** `CHANGELOG.md` has a published release, and `testdata/releases/` has no folder for it
- **THEN** the test fails and names the command that makes the folder

### Requirement: NFR-DATA-003 Storage ≤ 50 MB per 90-minute session with default settings
The recorded streams of a 90-minute session with the default settings SHALL take 50 MB or less.

Priority: S (Should) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the chunk writers record 90 minutes of aim records at 250 fps, the audio envelope at its nominal rate and one system performance record each second, with the default `storage.chunk_target_ms`
- **THEN** the chunks take 50 000 000 bytes or less before compression

### Requirement: NFR-DATA-004 The versions 1.x keep each public name
Within a major version, the station SHALL keep each public name: the routes of the REST API, the commands, the requests and the messages of the live stream, the error codes, the setting keys with their choices, and the columns of the CSV files. The list `testdata/compatibility/v1.txt` SHALL have each of these names.

Priority: M (Must) · Milestone: M9 · Ref: 16 §7.1, 17 §5

#### Scenario: A name goes away
- **WHEN** a change removes or renames a route, a command, a message, an error code, a setting key, a choice of a setting or a CSV column, and the list still has the former name (`crates/oosst-station/src/compatibility_tests.rs`)
- **THEN** the test fails and shows each name that is gone

#### Scenario: A new name
- **WHEN** a change adds a name that the list does not have
- **THEN** the test fails and shows the new name, so that a person checks it before the list gets it
