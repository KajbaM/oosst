# Proposal

## Why

NFR-LAT-001 asks for an aim latency p95 ≤ 25 ms after the mid-exposure time at 100 fps, plus one frame period for the spike look-ahead. The soak measured `lat_capture_ms` p95 ≈ 33 ms at 250 fps (limit 29 ms). The input loop of the station forwarded the camera samples to the session actor only every 20 ms, which added up to 20 ms.

## What Changes

- The input loop forwards the camera samples every 5 ms (`INPUT_TICK`). The session snapshot, the capture control, the audio and the shot decisions stay at 20 ms (every 4th tick) (`crates/oosst-station/src/main.rs`). A 120 s release soak gives a largest p95 of 21.5 ms.
- The soak checks the aim latency in a release build: the largest p95 of its samples every 30 s is above 0 and at most 29 ms (`crates/oosst-station/tests/soak.rs`).
- Concrete scenarios replace the placeholder of NFR-LAT-001. `LIMIT` in `xtask/src/placeholders.rs` goes down by 1.
- Not tested: the p95 ≤ 10 ms after the frame arrival (the station does not measure the arrival time, `lat_arrival_ms` is `null`) and the real camera at 100 fps.
- Finding: the soak drift check (p95 at the end ≤ 1.1 × p95 at the start) uses one sample at each end. A sample without aim points in its window gives 0, and the check then passes without data.

## Capabilities

### Modified Capabilities

- `nfr-latency`: NFR-LAT-001.

## Impact

`crates/oosst-station/src/main.rs`, `crates/oosst-station/tests/soak.rs`, `openspec/specs/nfr-latency/spec.md`.
