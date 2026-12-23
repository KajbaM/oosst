# Proposal: library-job-session

## Why

The route of a library restore and of "Delete all sessions" checks that no session is open. Another client can start a session between this check and the job. The job then replaced the library under the running session. Also, a restore did not close a discarded session: at the end of its undo window, the station deleted the same session in the restored library.

## What Changes

- The session actor refuses a library job while a session is created, running or paused. The route answers 409.
- A library job also closes a discarded session, so its undo window has no effect on the new library.

## Capabilities

### Modified Capabilities

- `settings`: FR-SET-009.

## Impact

- `oosst-station`: `session_actor/mod.rs`, `data_api.rs`.
- No API change: the answer 409 `conflict` exists.
