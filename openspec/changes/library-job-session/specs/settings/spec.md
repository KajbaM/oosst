## MODIFIED Requirements

### Requirement: FR-SET-009 Data page (location, backups, export/import, delete)
The Settings page SHALL have a Data section with the library location and size, the backups (the automatic daily backups of FR-DATA-006, a manual backup and a restore), the settings and session file transfers, and the deletion of all sessions after a confirmation.

Priority: M (Must) · Milestone: M8 · Ref: 16 §7–8 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Location and backups
- **WHEN** the owner opens Settings → Data
- **THEN** the section shows the library path, its size, the number of sessions and the backups with their time, size and kind (automatic or manual)

#### Scenario: Daily backups
- **WHEN** the station runs on a day without an automatic backup
- **THEN** it writes one, and it keeps only the newest `storage.backups_keep` automatic backups (default 7)

#### Scenario: Backup now
- **WHEN** the owner selects "Backup now"
- **THEN** a manual backup is in the list, and it is never pruned

#### Scenario: Restore
- **WHEN** the owner restores a backup and confirms it while no session is open
- **THEN** the station first backs up the current library, then the library has the content of the backup, and History lists its sessions

#### Scenario: Restore refused during a session
- **WHEN** a session is created, running or paused
- **THEN** the restore and the delete answer 409 and nothing changes

#### Scenario: Delete all sessions
- **WHEN** the owner types `DELETE` and confirms "Delete all sessions"
- **THEN** the station backs up the library, deletes every stored session, and keeps shooters, equipment, calibration, presets, targets and settings

#### Scenario: Session starts during the request
- **WHEN** a client starts a session after the station checked a restore or a delete request (`fr_set_009_the_actor_refuses_a_library_job_during_a_session`)
- **THEN** the station refuses the job with 409, and the library does not change

#### Scenario: Restore during the undo window of a discard
- **WHEN** the owner restores a backup or deletes all sessions while the undo window of a discarded session is open
- **THEN** the station closes the discarded session, and the end of its undo window deletes nothing in the new library
