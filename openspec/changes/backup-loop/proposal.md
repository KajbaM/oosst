# Proposal: backup-loop

## Why

In two cases the station writes a full copy of the library each minute and deletes it at once:

- The clock of the computer is wrong, for example a PC with an empty clock battery and no network. The new backup then has an older name than the 7 others, so the prune deletes it. The library has no backup of the day. A run of the real station shows 2 copies in 66 s, and none stays.
- `storage.backups_keep` is 0.

## What Changes

- The prune keeps the backup that the station just wrote.
- With `storage.backups_keep` 0 the station deletes the automatic backups and writes none.

## Capabilities

### Modified Requirements

- `data-storage`: FR-DATA-006.

## Impact

- `crates/oosst-station/src/history/backups.rs`, `history/mod.rs`, `data_api.rs`, `docs/design/16-data-model-and-storage.md` §8.
