## MODIFIED Requirements

### Requirement: NFR-REL-003 Camera and microphone disconnects are detected within 1 s
The station SHALL detect a camera or microphone disconnect within 1 s of the last data and SHALL recover the device as FR-CAP-008 specifies. FR-CAP-008 gives the full behaviour; this requirement keeps the reliability scenarios.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the simulator injects a camera disconnect of 3 s during a camera session, after the user set the camera control Brightness to 200
- **THEN** `camera.link.status` of `GET /api/v1/diagnostics` is `lost` with `last_detection_ms` at most 1000 and a `last_error` that contains "disconnected", then `connected` with `recoveries` 1, and Brightness is 200 again

#### Scenario: Microphone disconnect
- **WHEN** the simulator injects a microphone disconnect of 3 s
- **THEN** `audio.link.status` is `lost` with `last_detection_ms` at most 1000, `audio.running` is false with an error that starts with "Microphone lost", and then the station runs the same microphone again with `recoveries` 1

#### Scenario: Stalled microphone
- **WHEN** the microphone delivers no audio for 2 s without an error
- **THEN** the station marks it `lost` after 500 ms to 1000 ms with "Microphone lost: no audio for 500 ms", recovers it, and the session stays running through all faults

### Requirement: NFR-REL-006 Automatic daily database backup
The station SHALL write and prune the automatic backups of the library as FR-DATA-006 specifies (each day; the newest `storage.backups_keep` are kept, default 7), and SHALL let the owner restore a backup from the Data page.

Priority: S (Should) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station starts, or it runs on a day that has no automatic backup
- **THEN** it writes `backups/oosst-<UTC stamp>-auto.db` next to the library with `VACUUM INTO` within one hour, and logs a failed backup and tries again in the next hourly check

#### Scenario: Seven automatic backups
- **WHEN** the backup folder has 9 automatic backups and 1 manual backup, and `storage.backups_keep` has its default 7
- **THEN** the prune deletes the 2 oldest automatic backups and keeps the manual backup

#### Scenario: Restore through the UI
- **WHEN** the owner selects "Restore the backup of …" on the Data page and confirms the restore while no session is open
- **THEN** the station writes a safety backup, the library has the content of the backup, and the page shows "The backup is restored."

#### Scenario: Restore refused
- **WHEN** a session is open, or the backup name is not a backup of the list (for example `../oosst.db`)
- **THEN** the station answers 409, or 404, and the library does not change

## RENAMED Requirements

- FROM: `### Requirement: NFR-REL-006 Automatic daily database backup (7 kept)`
- TO: `### Requirement: NFR-REL-006 Automatic daily database backup`
