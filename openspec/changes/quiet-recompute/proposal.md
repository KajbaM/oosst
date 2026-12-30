# A software update is not a change of the user

## Why

After an update of the software, the station computes each stored session again with the new core. This automatic job had two defects:

- It set the change time of the session (`updated_utc`) to the current time. The range hub compares this time to find a session that the user changed on the hub. After an update of the hub and the lanes, each collected session looked like such a session. The hub showed a conflict for it, and did not collect it.
- It used the default control time and not the control time of the session. The stored metrics of a session with another control time thus changed. An import of a session file had the same defect. FR-MET-002 tells that a stored session keeps its values.

## What Changes

- The automatic job keeps `updated_utc` and the control time of the session.
- A recompute that the user starts sets `updated_utc`, as before.

## Capabilities

### Modified Capabilities

- `scoring`: FR-SCO-009.

## Impact

`crates/oosst-station/src/history/recompute.rs`, `op.rs`, `mod.rs`, `worker.rs`, `handle.rs`; `docs/design/16` §6. The data format does not change.
