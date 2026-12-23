# Proposal: unreadable-session

## Why

One stored session with damaged data, for example after a disk error, had an effect on the complete library. The session list and the progress view gave an error, so no session was visible. When the damaged session was not ended, the station did not open the library at its next start. The import accepted a session file with damaged data and thus brought the problem into a good library.

## What Changes

- The session list shows a session with unreadable data with the status `unreadable`. The progress view leaves it out and logs it.
- The start of the station marks such a session as `recovered` and does not change its data.
- The import refuses a session file with unreadable data.

## Capabilities

### Modified Capabilities

- `history`: FR-HIST-001.
- `data-storage`: FR-DATA-005.

## Impact

- `crates/oosst-station/src/history/`: `stored.rs`, `mod.rs`, `archive.rs` and `removal.rs`.
- No change for a session with readable data. No schema change.
