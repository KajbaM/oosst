## Why

A correction or a recalibration with the scope `session` or `series` copies the calibration versions in its scope. The new version gets an event at the time of the copied event, and the new event replaces the old one. The next correction copied both events, although only the last one is in force. Thus each correction doubled the number of versions and events of the session.

In a test session with three shots, correction 14 added 8192 versions and needed 5.9 s. With the change, it adds one version and needs 4 ms. The same rule applies to the corrections of a running session: there, the storage of the shots waits for this work.

## What Changes

- A correction, a recalibration and a restore use only the version in force at each time of the scope.
- The positions, the scores and the version of each shot do not change. A library that has superfluous versions stays correct, because the last event at each time was always the one in force.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `calibration`: FR-CAL-011 and FR-CAL-014 each get a scenario for repeated changes.

## Impact

- `oosst-station`: `history/calibration.rs`, `history/recalibration.rs`. No change of the schema or the protocol.
- `docs/design/16` §4.7a.
