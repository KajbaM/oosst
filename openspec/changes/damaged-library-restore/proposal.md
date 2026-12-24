# Proposal: damaged-library-restore

## Why

A test with a damaged library file shows that the station stops with the message `Error: file is not a database`. The message does not name the file or a solution. A Raspberry Pi station then starts and stops without an end.

The station has daily backups, but only the running station can restore them. So the user must find and rename the files by hand. A WAL file that stays beside the restored backup can damage the backup too.

## What Changes

- The message at the start names the library, the reason and the time of the newest good backup, and tells what to do.
- The new command `oosst-station restore-library` puts the newest good backup in place. It keeps the damaged library.
- The command refuses a good library, a library in use, and a library without a good backup.

The station does not restore a backup itself. This is the open question Q-DATA-14 for the project owner.

## Capabilities

### New Requirements

- `nfr-reliability`: NFR-REL-010.

## Impact

- `crates/oosst-station/src/history/repair.rs` (new), `history/backups.rs`, `cli.rs`, `main.rs`.
- `docs/design/14-system-architecture.md` §10, `16-data-model-and-storage.md` §8, `21-open-questions-and-assumptions.md`, `docs/user/troubleshooting.md`, `docs/user/install/raspberry-pi.md`. No change of the API and of the library schema.
