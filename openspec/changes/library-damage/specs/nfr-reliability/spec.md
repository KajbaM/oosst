## MODIFIED Requirements
### Requirement: NFR-REL-010 The user can restore a damaged library
When the library does not open, or when its file is empty and a good backup or WAL content exists, the station SHALL stop without a change of the library. The message SHALL name the library, the reason and what to do. `oosst-station restore-library` SHALL put the newest good backup in the place of a damaged library and SHALL keep the damaged library with its WAL file. It SHALL change nothing for a good library, for a library in use, or without a good backup.

Priority: M (Must) · Milestone: - · Ref: 16 §8

#### Scenario: Library with a damaged header
- **WHEN** the start of the library file has no valid content, the newest backup is damaged and an older backup is good, and the user runs `restore-library` (`crates/oosst-station/src/history/tests_repair.rs`)
- **THEN** the library has the sessions of the older backup, `oosst.damaged-1.db` has the content of the damaged library, and its WAL file is beside it

#### Scenario: Paired devices
- **WHEN** the owner revoked a device after the backup, and a page of the session table is damaged
- **THEN** the other devices stay paired, and the revoked device stays revoked; when the list of the devices is not readable, no device is paired and the command says so

#### Scenario: Command refused
- **WHEN** the library is good, the station runs, or no good backup exists
- **THEN** the command ends with an error that gives the reason, and no file changes

#### Scenario: Message at the start
- **WHEN** the station starts with a damaged library
- **THEN** it stops with a message that has the path of the library, the time of the newest good backup and the command `oosst-station restore-library`

#### Scenario: Empty library file
- **WHEN** the library file has 0 bytes and no WAL content, for example after a power cut, and the station starts (`crates/oosst-station/src/history/tests_repair.rs`)
- **THEN** with a good backup the station stops with the message of a damaged library, and `restore-library` puts the backup in its place; without a backup the station starts with a new library

#### Scenario: Empty library file with a WAL file
- **WHEN** the library file has 0 bytes, its WAL file has content, and the station starts (`crates/oosst-station/src/history/tests_repair.rs`)
- **THEN** the station stops with the message of a damaged library, with and without a good backup, the WAL file does not change, and `restore-library` puts the backup in its place and keeps the WAL file beside `oosst.damaged-1.db`
