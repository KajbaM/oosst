# Proposal: disk-full-recovery

## Why

A run of the real station on a small RAM disk that became full shows this:

- The session paused, the library stayed good, and the session continued after the disk had space again. This part is correct.
- The station tried the failed write about 200 times per second. Each try sent an error and the session state to all clients.
- The banner "Storage error: database or disk is full" stayed until a restart, although the writes worked again.
- The log had no line about the failure.

## What Changes

- After a failed write, the next automatic try starts after 1 s. A command that needs a write tries at once.
- The diagnostics have the current storage problem. It ends with the next good save or backup, and the banner goes away. The count of failed writes stays in the diagnostics.
- The log has one line when a problem starts and one line when it ends.
- The refusal of a command, for example the restore of a damaged backup, is not a storage problem. The user gets it as the answer of the command.

## Capabilities

### New Requirements

- `nfr-reliability`: NFR-REL-011.

## Impact

- `crates/oosst-station/src/session_actor/outbox.rs`, `history/mod.rs`, `web/src/diagnostics.ts`, `stationStatus.ts`.
- `docs/design/14-system-architecture.md` §10. `GET /api/v1/diagnostics` has the new field `history.problem`.
