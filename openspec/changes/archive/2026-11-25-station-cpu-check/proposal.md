# Proposal

## Why

NFR-PERF-003 (station CPU ≤ 35 % of one core at 100 fps MJPEG 640×480) has the migration placeholder. The simulated camera renders frames in the station process, so a simulator run overstates the CPU.

## What Changes

- `crates/oosst-station/tests/cpu.rs` (ignored; the nightly workflow runs it in release mode) records a 20 s MJPEG 640×480 dataset at 100 fps with `record-raw`, then samples the CPU time of the `replay` process from `/proc` over 10 s while the recorded frames and audio go through the live pipeline. On the development machine: 21 % of one core.
- A concrete scenario replaces the placeholder. `LIMIT` goes down by 1.
- Not covered: the two connected clients (`replay` serves no HTTP) and the reference laptop (`openspec/GAPS.md`).

## Capabilities

### Modified Capabilities

- `nfr-performance`: NFR-PERF-003.

## Impact

A test and `openspec/specs/nfr-performance/spec.md`.
