# Proposal

## Why

NFR-LAT-004 (t_shot to `shot.created` ≤ 100 ms) and NFR-LAT-005 (command to state at all clients ≤ 150 ms) have the migration placeholder, and no test measured them. A first measurement gave 70–92 ms for the shot: the input loop ran the shot decider only every 20 ms.

## What Changes

- The input loop runs the audio step (envelope records, shot decisions, snippets) every 5 ms tick with the snapshot of the last 20 ms housekeeping tick (`crates/oosst-station/src/main.rs`). The shot latency is then 70–76 ms; the floor is the 60 ms feature window after the onset (docs/09 §4).
- `crates/oosst-station/tests/latency.rs` measures both with the simulated devices and two WebSocket clients on loopback.
- Concrete scenarios replace the placeholders. `LIMIT` in `xtask/src/placeholders.rs` goes down by 2.
- Not measured: G7 (150 ms) and a real LAN.

## Capabilities

### Modified Capabilities

- `nfr-latency`: NFR-LAT-004, NFR-LAT-005.

## Impact

`crates/oosst-station/src/main.rs`, `crates/oosst-station/tests/latency.rs`, `openspec/specs/nfr-latency/spec.md`.
