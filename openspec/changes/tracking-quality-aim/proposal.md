# The tracking quality does not count the time with the gun down

## Why

The footer item `track` divides the valid samples by all processed frames. Between two shots, the shooter puts the gun down, and the camera does not see the target. A normal air pistol session then shows a value of 40 % to 60 % in red, although the tracking has no fault. A warning that is always there hides a real fault, for example a reflection that breaks the trace.

## What Changes

- The tracker counts the lost samples between two valid samples that are at most `trace.trace_gap_ms` apart. After a longer time, the aiming episode ended, so the gun was away from the target.
- The tracking quality is the valid samples over the valid and these lost samples. The live message `perf` and the page use the same rule.
- Without a target for 10 s, the footer shows "--" without a warning level.

## Capabilities

### Modified Capabilities

- `tracking`: FR-TRK-005.

## Impact

`crates/oosst-core/src/vision/tracker.rs`, `tracker_io.rs`; `crates/oosst-station/src/perf.rs`; `web/src/stationStatus.ts`. New counter `lost_in_aim` in the tracker diagnostics. The scores, the metrics and the stored data do not change.
