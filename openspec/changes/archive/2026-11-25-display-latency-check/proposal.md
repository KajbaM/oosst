# Proposal

## Why

NFR-LAT-002 (capture to the local display, p95 ≤ 50 ms, by the protocol clock sync) has the migration placeholder. The browser already measures the age of each aim sample on arrival with the ping/pong clock (FR-NET-005) and reports `e2e_p95_ms` in `client.perf`, but no test checked the limit.

## What Changes

- An e2e test in the serial `calibration-wizard` project starts a simulator station, opens the live view and reads `e2e_p95_ms` from the diagnostics (32 ms in a debug build).
- A concrete scenario replaces the placeholder. `LIMIT` goes down by 1.
- Not covered: the draw after the arrival (at most one display frame), and a coach device over Wi-Fi (120 ms) (`openspec/GAPS.md`).

## Capabilities

### Modified Capabilities

- `nfr-latency`: NFR-LAT-002.

## Impact

`web/e2e/wizard.spec.ts`, `openspec/specs/nfr-latency/spec.md`.
