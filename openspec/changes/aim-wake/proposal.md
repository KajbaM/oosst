# Proposal

## Why

The Linux Nightly soak 50844412283 (2026-12-21) failed with "latency accumulates: p95 2.68 → 7.12 ms". The latency did not accumulate. The input loop looks for new camera samples every 5 ms, and the camera delivers a frame every 10 ms. So each sample waits between 0 and 5 ms, and the wait depends on the phase between the two clocks. In most runs the phase stays: the stage "vision to actor" is 1.7, 3.8 or 5.1 ms for the full 2 h. In this run the phase changed between the start value and 360 s.

The check compares the end of the run with its start, so a phase change makes it fail at random. The wait is also latency that the user does not need.

## What Changes

- The vision thread wakes the input loop for each frame. The loop then forwards the new samples at once.
- The 5 ms tick stays for the shot decisions and the housekeeping. It also forwards samples, so a lost wake costs at most 5 ms.

Measured on the development host (release, p95 of "vision to actor"): 0.27 ms at 100 fps and at 250 fps. Before: 1.7 to 5.1 ms on the runner. The runtime threads use 0.03 and 0.05 of one core.

No limit of a test changes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-latency`: NFR-LAT-001 says that a sample does not wait for a periodic tick.

## Impact

- `crates/oosst-station`: `main.rs` (input loop), `camera.rs`, `camera/platform.rs`, `tests/latency.rs`.
