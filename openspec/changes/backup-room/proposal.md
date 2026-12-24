## Why

Before the first migration, an update writes a complete copy of the library. When the disk has no room for it, the station does not start. On a Raspberry Pi without a screen, the owner then cannot delete a file, because the browser needs a running station. Up to 7 automatic backups can be the cause.

On a disk without any free space, SQLite cannot open the library, also without an update. The message then blamed the access rights.

Two more faults came up:

- The copy of the update never showed in the list of the backups. The user could not see, restore or delete it.
- A restore of an older backup wrote its own copy with the same name. The older data replaced the copy of the update.

## What Changes

- The oldest automatic backups make room for the copy of an update. The newest automatic backup and all manual backups stay.
- The same rule makes room at the start when less than 8 MB are free. The message names the full disk.
- The automatic backup of the day first deletes the backups that the keep count deletes after it, when the disk has no room.
- The list of the backups has the copy of an update with the kind "BEFORE UPDATE".
- A restore and the import of a session file make no copy of the update.

## Capabilities

### Modified Capabilities
- `nfr-installability`: NFR-INST-003 (the list) and NFR-INST-004 (two scenarios).
- `nfr-reliability`: NFR-REL-014 has the scenario "Full disk at the start".
- `data-storage`: FR-DATA-006 has the scenario "Daily backup without room".

## Impact

`history/backups.rs`, `history/schema.rs`, `history/repair.rs`, `history/archive.rs`, `DataSettings.tsx`.
