## Why

On a full disk, the station cannot leave the problem. A test on 2026-12-24 with a full disk of 30 MB showed it: the end of the session, the delete of a session and a settings change all fail, because each of them needs a write. On a computer with a desktop, the user can delete other files. On a Raspberry Pi without a screen, the owner has only the browser.

SQLite also uses the pages of deleted sessions again, but the readiness list did not count them. After the user deleted sessions, the list still showed too little space.

## What Changes

- The station pauses the session when less than 64 MB of room is left. It refuses a new session, a start and a resume until 96 MB are free. The end of a session, deletes and settings have the room that they need.
- Room is the free space of the disk and the pages in the library that hold no data.
- A backup starts only when the disk has room for the copy and the 64 MB. The station refuses an import while the room is too small.
- The disk item of the readiness list counts the reusable pages.

## Capabilities

### Modified Capabilities
- `nfr-reliability`: new requirement NFR-REL-014.
- `profiles`: FR-PRO-003 has the scenario "Deleted sessions give space".

## Impact

`history/room.rs` (new), `history/backups.rs`, the session actor, `readiness_api.rs` and `oosst_core::readiness`. When another program fills the disk to the last byte, the behaviour of NFR-REL-011 stays.
