# The station does not go on without its input

## Why

A panic in the camera, the sound or the History has a recovery. A panic in a task of the async runtime has none: the runtime ends only this task. The station then looks alive, but a part of it is missing until the next start:

- Without the input loop, the station takes no sample and no shot, and the page shows no reason.
- Without the session actor, the station refuses each command, but the program and the page stay open.

No such defect is known. A shooter who loses a series needs a station that recovers from an unknown one.

## What Changes

- A guard starts these tasks again 1 s after a panic: the input loop, the checks of the devices, the performance values, the hole detection, the daily backup, the request to stay awake, the live stream to the pages, and on the range hub the check of the lanes and the collection of the sessions. The input loop starts again also after an end without a panic.
- Each restart goes to the log and to the counter `station.task_restarts` of the diagnostics, and the page shows a message.
- After the end of the session actor, the station stops with an error. The service of the Raspberry Pi and of Linux starts it again (`Restart=on-failure`). The next start shows the session as `recovered`.

## Capabilities

### Modified Capabilities

- `nfr-reliability`: new requirement NFR-REL-021.

## Impact

`crates/oosst-station/src/task_guard.rs` (new), `main.rs`, `device_watch.rs`, `diagnostics.rs`, `hub.rs`, `hub_identity.rs`, `hub_collect.rs`; docs/14 §10, docs/17. A new field in the diagnostics; no other change of the API.
