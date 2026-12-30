## MODIFIED Requirements

### Requirement: FR-DATA-005 Import .oosst with conflict handling (transactional)
The station SHALL import a `.oosst` session file in one transaction: a new session is added with its missing dependencies, an identical session changes nothing, and for a different session with the same id the user selects Replace, Copy or Cancel (`21` Q-DATA-12).

Priority: M (Must) · Milestone: M8 · Ref: 16 §7 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: New session
- **WHEN** the user imports a `.oosst` file of a session that the library does not have
- **THEN** the session is in the History list with all its shots, traces and metrics, and its shooter, equipment profile, calibration profile and custom target are added when the library does not have them

#### Scenario: Identical session
- **WHEN** the user imports a file of a session that the library has with the same content
- **THEN** nothing changes and the answer has `"status": "identical"`

#### Scenario: Conflict
- **WHEN** the user imports a file of a session that the library has with other content
- **THEN** the station answers 409 `conflict` with both titles and start times, and the History view asks "Replace", "Copy" or "Cancel"; Replace imports again with `on_conflict=replace` and the stored session is replaced; Cancel changes nothing

#### Scenario: Refused file
- **WHEN** the file is not an OOSST library, has a newer schema version, has a view or a trigger that no OOSST library has, or does not hold exactly one session (`crates/oosst-station/src/history/archive_tests.rs`)
- **THEN** the station answers 400 and the library does not change

#### Scenario: Transaction
- **WHEN** a write fails in the middle of an import
- **THEN** the library has none of the rows of the file

#### Scenario: Import as copy
- **WHEN** the user selects "Copy" in the conflict prompt, and the client imports again with `on_conflict=copy`
- **THEN** the station answers `"status": "copied"` with the new session id, the History list has the stored session unchanged and a new session with the shots, traces, metrics, annotations and attachments of the file, no row of the new session has an id of the stored session, and the new session has an audit entry that names the id of the source session

#### Scenario: Invalid conflict choice
- **WHEN** a client imports with an `on_conflict` value other than `replace` or `copy`
- **THEN** the station answers 400 `invalid_args` and the library does not change

#### Scenario: Replace of the held ended session stays
- **WHEN** the user ends a session in Live, and then imports a file of the same session with other content with `on_conflict=replace`
- **THEN** the answer has `"status": "replaced"`, Live has no session, 2 s later the stored session still has the content of the file, and a later change of the notes keeps the title of the file (`crates/oosst-station/tests/session_archive.rs`)

#### Scenario: Replace of the active session is refused
- **WHEN** a client imports a file with `on_conflict=replace` for the created, running or paused session
- **THEN** the station answers 409 `invalid_state`, the session continues, and the library does not change

#### Scenario: File with unreadable data
- **WHEN** the user imports a session file whose session data cannot be read (`crates/oosst-station/src/history/tests_backup.rs`)
- **THEN** the station refuses the file and the library does not change

#### Scenario: Session file of a session with a target swap
- **WHEN** a camera session with a target swap is exported and imported in another library
- **THEN** the file has the calibration profile of each target, and the import keeps the scores and the calibration events

#### Scenario: The page after an import
- **WHEN** History shows shot 4 of a session and the user imports a session with two shots (`web/e2e/episodeReplay.spec.ts`)
- **THEN** History opens the imported session with its shot 2

#### Scenario: Rows of other tables
- **WHEN** a prepared file has a `paired_client` row and an `app_setting` row, each with a `session_id` column (`crates/oosst-station/src/history/archive_tests.rs`)
- **THEN** the import adds the session, and the library has no new paired client and no new setting

#### Scenario: Library with its own calibration of a target
- **WHEN** the library has a calibration profile for the equipment and the second target of a session file, with another id than in the file (`crates/oosst-station/src/history/tests_faces.rs`)
- **THEN** the import adds the calibration versions of the file to the profile of the library and keeps the calibration events of both faces, the current version of that profile does not change, and a second import of the file is `identical`

#### Scenario: File with a wrong value
- **WHEN** a session file has a damaged page or index, a value of a type that its column does not have, a text that is not UTF-8, a `*_json` column without JSON, a number above 2^53 (also in JSON or as a time in a stream), a wrong frame size, no value in a required column, a target definition that the target editor refuses, also one of a target swap, or a part of a stream that does not decode (`crates/oosst-station/src/history/archive_tests.rs`)
- **THEN** the station answers 400 with the name of the column, the target or the stream, and the library does not change, so that the session list and the other sessions stay readable
