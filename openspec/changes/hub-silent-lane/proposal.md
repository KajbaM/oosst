# A silent lane does not hold the range

## Why

A range command waits for the answer of each selected lane. A lane without power or network gives no answer, so the hub waits until its time-out. A test with a stopped lane took 5.3 s. The range bar locked all its buttons for this time, so the range officer could not pause the other lanes.

## What Changes

- A command locks the buttons of the range bar for at most 1 s. After that, the bar tells that a lane did not answer yet.
- The hub sends a lane no second command before the lane answered the first one or the time-out ended. Two requests on two connections could arrive in the wrong order.

## Capabilities

### Modified Capabilities

- `hub`: new requirement FR-HUB-021.

## Impact

`crates/oosst-station/src/hub_range.rs`, `web/src/hub/RangeBar.tsx`, docs/13 §5.4, docs/17 §4.9, `docs/user/use/range-hub.md`. A range command has one new error code for a lane, `lane_busy`.
