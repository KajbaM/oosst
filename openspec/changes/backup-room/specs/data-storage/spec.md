## MODIFIED Requirements

### Requirement: FR-DATA-006 Automatic daily backups with a keep count
The station SHALL write an automatic backup of the library at the start and then once per day, SHALL keep the newest `storage.backups_keep` automatic backups (default 7, 0: none) and every manual backup, and SHALL restore a backup on request. Both SHALL run only without an open session. It SHALL list only complete backups and refuse a damaged one. A restore SHALL keep the paired clients.

Priority: S (Should) · Milestone: M9 · Ref: 16 §8 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a station starts with a library (`crates/oosst-station/tests/data_page.rs`)
- **THEN** the data page lists an automatic backup, and a backup restored after the session ends brings the stored sessions back, while restore answers 409 during an open session

#### Scenario: Seven automatic backups are kept
- **WHEN** the library folder has more automatic backups than `storage.backups_keep` (`crates/oosst-station/src/history/backups.rs`)
- **THEN** the prune keeps the newest seven automatic backups and every manual backup

#### Scenario: The keep count is a setting
- **WHEN** the prune runs with `storage.backups_keep` 3, then 0 (`crates/oosst-station/src/history/backups.rs`)
- **THEN** it keeps the newest three automatic backups, then none; the default of the settings schema is 7

#### Scenario: Incomplete backup
- **WHEN** a backup stops with an error, or a power loss leaves an incomplete file (`crates/oosst-station/src/history/backups.rs`)
- **THEN** no backup of this day is in the list, the next backup deletes the incomplete file, and the station writes the backup of the day

#### Scenario: Damaged backup
- **WHEN** the owner restores a backup whose second half has no content (`crates/oosst-station/src/history/tests_backup.rs`)
- **THEN** the station refuses it with 409 `damaged_backup`, and the library does not change

#### Scenario: Restore of a backup of an open session
- **WHEN** a backup has a running session and a discarded session, and the owner restores it (`crates/oosst-station/src/history/tests_backup.rs`)
- **THEN** the running session is `recovered` and can be deleted, and the discarded session is not in the library

#### Scenario: Paired clients after a restore
- **WHEN** the owner revokes a client and pairs another one after a backup, and then restores the backup (`crates/oosst-station/src/history/tests_backup.rs`)
- **THEN** the revoked client stays revoked, the new client stays paired, and the station keeps its id

#### Scenario: Backup during a write
- **WHEN** a backup runs while a write of the library is open (`crates/oosst-station/src/history/tests_backup.rs`)
- **THEN** the backup has the last committed content, and neither waits for the other

#### Scenario: Wrong clock
- **WHEN** the folder has 7 automatic backups with later times than the clock of the computer, and the station writes the backup of the day (`crates/oosst-station/src/history/tests_backup.rs`)
- **THEN** the new backup stays, the oldest of the others is deleted, and the next check of this day writes no backup

#### Scenario: No automatic backups
- **WHEN** `storage.backups_keep` is 0 and the backup of the day is due
- **THEN** the station deletes the automatic backups and writes none

#### Scenario: Daily backup without room
- **WHEN** the disk has no room for the automatic backup of the day (`crates/oosst-station/src/history/backups.rs`)
- **THEN** the station first deletes the oldest automatic backups that the keep count deletes after the new backup, and then tries the backup; when their size is not sufficient, it deletes none
