## Why

A review on 2026-12-25 found two defects of a zero change in a session with the scope `series` or `session`.

1. When the write of the change to the library failed (for example on a full disk), the station told the user about the error and moved the shots back. The trace samples stayed at their new place, and the next write moved the stored samples. A repeated change moved them a second time.
2. Two devices that changed the zero at the same time both started from the same old zero. The shots moved two times, and the stored zero moved one time.

## What Changes

- A zero change that is not stored changes nothing: the station also moves the trace samples back, and no later write moves the stored samples.
- The station does one zero change after the other. Each change starts from the zero of the change before it.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `calibration`: FR-CAL-014, two scenarios.

## Impact

- `crates/oosst-station/src/session_actor/` (`shots.rs`, `lifecycle.rs`) and `zero.rs`. No change of the API, the database or the settings.
