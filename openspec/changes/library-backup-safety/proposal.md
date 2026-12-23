# Proposal: library-backup-safety

## Why

A backup got its final name before it was complete. After a full disk or a power loss, the incomplete file counted as the backup of the day, it moved a good backup out of the keep count, and a restore copied it into the library. A restore also brought back the paired clients of the time of the backup, so a revoked client could connect again after the next start. A backup made during a session gave a session that stayed `running` and that the user could not delete. The daily backup ran on the thread that saves the session, so the shots of a running session waited for the copy of the whole library.

## What Changes

- A backup is written to a file with the extension `.part`, flushed to the disk and then renamed. An error deletes the file. The next backup deletes the file of a backup that a crash stopped.
- A restore checks the backup first and answers 409 `damaged_backup` for a damaged one. It prepares a copy, then changes the library in one step.
- A restored session that was open at the time of the backup is `recovered`.
- The paired clients and the station id of the library stay as they are.
- After a restore, the station applies the equipment profile and the calibration versions of the library, as after a start.
- A backup uses its own read connection, so the saves of a session do not wait for it. The daily backup waits for the end of an open session.
- `GET /api/v1/data` counts all sessions. Before, the count stopped at 500.

## Capabilities

### Modified Capabilities

- `data-storage`: FR-DATA-006.

## Impact

- `crates/oosst-station/src/history/backups.rs`, `history/mod.rs`, `history/paired.rs`, `history/station.rs`, `data_api.rs`, `equipment_api.rs`.
- `history.write_us` has no kind `backup` any more (docs/17 §4.6).
- No change to the database schema.
