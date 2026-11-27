# Proposal

## Why

The station did not report the difference between the arrival time and the frame time of a camera frame, so the hardware check could not measure the driver and USB delay (`openspec/GAPS.md`, FR-CAP-003). The `perf` channel sent `lat_arrival_ms` as `null`.

## What Changes

- The vision thread records the arrival time minus the frame time of each frame with a driver timestamp in a lock-free histogram (64 bins of 0.5 ms). The camera performance document has the cumulative bins.
- The `perf` channel sends `lat_arrival_ms` `{p50, p95, samples}` over the last 5 s; a percentile is the upper edge of its bin.
- The footer "lat" title shows the frame arrival latency.

## Capabilities

### Modified Capabilities

- `capture`: FR-CAP-003.

## Impact

Station `camera.rs`, `camera/platform.rs`, `camera/frame_time.rs`, `perf.rs`; web `stationStatus.ts`, `i18n.ts`, `stationStatus.test.ts`; docs/17; `openspec/GAPS.md`.
