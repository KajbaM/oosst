## Why

FR-DATA-009 says that a replay does not depend on the processor load. One comparison with the clock of the computer was left: at the first read of a session, the station ignored each sample that was older than `trace.gap_break_ms`. This rule is right for a live camera with an earlier preview. A replay on a loaded computer can be later than this limit, and then it lost its first samples.

## What Changes

- At the first read, a session with a source without drops (`replay`, `record-raw --simulate`) uses each sample.
- A live source does not change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `data-storage`: FR-DATA-009, a replay that is late at its start.

## Impact

- `oosst-station`: `camera.rs`, `camera/platform.rs`.
