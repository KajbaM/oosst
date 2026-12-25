## Why

One thread writes all changes of the History library. The project owner asked for a check of each function for robustness (2026-12-24), and the check found three weak points of this thread:

- After an update, the station calculates each stored session again when the thread has no other work. A running session has such free moments between two saves. The next save then waits for the calculation, and the message of a new shot waits for the save. In a test with 40 old sessions, 8 of them were calculated in the first moments of a new session.
- An internal error (a panic) in one operation ended the thread. After that, the station could not store a session until its next start.
- The list of the backups cut the time out of a file name without a check of the name. A file such as `oosst-202é…-auto.db` in the folder stopped the Data page and the daily backup.

## What Changes

- The recompute in the background waits while a session is created, running or paused. It continues after the end of the session.
- An internal error in one operation gives an error for this operation only. The transaction is rolled back, and the thread continues.
- Only a file with a complete time in its name is a backup.
- When the stored preset and settings of a session cannot be read, an exclusion gives an error. Before, it used the default out-of-window policy without a message.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-reliability`: new requirement NFR-REL-017.

## Impact

- `oosst-station`: `history/mod.rs` (writer thread), `history/backups.rs`, `history/exclusion.rs`. No change of the schema, the protocol or the settings.
- `docs/design/16` §6.
